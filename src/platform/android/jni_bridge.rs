use super::bridge::Host;
use super::controller::AndroidController;
use jni::objects::{GlobalRef, JByteBuffer, JClass, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jintArray, JNI_FALSE, JNI_TRUE};
use jni::{JNIEnv, JavaVM};
use std::sync::{Arc, Mutex, OnceLock};

static JVM: OnceLock<JavaVM> = OnceLock::new();
static BRIDGE_CLASS: OnceLock<GlobalRef> = OnceLock::new();
static APP: Mutex<Option<AndroidController>> = Mutex::new(None);

struct JniHost;

impl Host for JniHost {
    fn request_clipboard_input(&self, kind: i32) {
        let _ = call_static("requestClipboardInput", "(I)V", &[JValue::Int(kind)]);
    }

    fn write_clipboard(&self, text: &str) -> bool {
        with_env(|env| {
            let s = env.new_string(text)?;
            let val = env
                .call_static_method(
                    bridge_class()?,
                    "writeClipboard",
                    "(Ljava/lang/String;)Z",
                    &[JValue::from(&s)],
                )?
                .z()?;
            Ok(val)
        })
        .unwrap_or(false)
    }

    fn open_url(&self, url: &str) {
        let _ = with_env(|env| {
            let s = env.new_string(url)?;
            env.call_static_method(
                bridge_class()?,
                "openUrl",
                "(Ljava/lang/String;)V",
                &[JValue::from(&s)],
            )?;
            Ok(())
        });
    }

    fn notify_config_path(&self, path: &str) {
        let _ = with_env(|env| {
            let s = env.new_string(path)?;
            env.call_static_method(
                bridge_class()?,
                "notifyConfigPath",
                "(Ljava/lang/String;)V",
                &[JValue::from(&s)],
            )?;
            Ok(())
        });
    }

    fn stop_service(&self) {
        let _ = call_static("stopPetService", "()V", &[]);
    }

    fn is_autostart_enabled(&self) -> bool {
        with_env(|env| {
            let val = env
                .call_static_method(bridge_class()?, "isAutostartEnabled", "()Z", &[])?
                .z()?;
            Ok(val)
        })
        .unwrap_or(false)
    }

    fn set_autostart_enabled(&self, enabled: bool) -> bool {
        with_env(|env| {
            let val = env
                .call_static_method(
                    bridge_class()?,
                    "setAutostartEnabled",
                    "(Z)Z",
                    &[JValue::Bool(if enabled { JNI_TRUE } else { JNI_FALSE })],
                )?
                .z()?;
            Ok(val)
        })
        .unwrap_or(false)
    }
}

fn bridge_class() -> Result<&'static GlobalRef, jni::errors::Error> {
    BRIDGE_CLASS
        .get()
        .ok_or(jni::errors::Error::JniCall(jni::errors::JniError::Unknown))
}

fn with_env<R>(
    f: impl FnOnce(&mut JNIEnv) -> jni::errors::Result<R>,
) -> Result<R, jni::errors::Error> {
    let jvm = JVM
        .get()
        .ok_or(jni::errors::Error::JniCall(jni::errors::JniError::Unknown))?;
    let mut env = jvm.attach_current_thread()?;
    f(&mut env)
}

fn call_static(method: &str, sig: &str, args: &[JValue]) -> jni::errors::Result<()> {
    with_env(|env| {
        let class = bridge_class()?;
        env.call_static_method(class, method, sig, args)?;
        Ok(())
    })
}

fn with_controller<R>(f: impl FnOnce(&mut AndroidController) -> R) -> Option<R> {
    let mut guard = APP.lock().unwrap_or_else(|e| e.into_inner());
    guard.as_mut().map(f)
}

fn read_jstring(env: &mut JNIEnv, s: &JString) -> String {
    match env.get_string(s) {
        Ok(v) => v.into(),
        Err(_) => String::new(),
    }
}

pub(crate) fn call_write_clipboard(text: &str) -> bool {
    with_env(|env| {
        let s = env.new_string(text)?;
        let val = env
            .call_static_method(
                bridge_class()?,
                "writeClipboard",
                "(Ljava/lang/String;)Z",
                &[JValue::from(&s)],
            )?
            .z()?;
        Ok(val)
    })
    .unwrap_or(false)
}

pub(crate) fn call_open_url(url: &str) {
    let _ = with_env(|env| {
        let s = env.new_string(url)?;
        env.call_static_method(
            bridge_class()?,
            "openUrl",
            "(Ljava/lang/String;)V",
            &[JValue::from(&s)],
        )?;
        Ok(())
    });
}

pub(crate) fn call_notify_config_path(path: &str) {
    let _ = with_env(|env| {
        let s = env.new_string(path)?;
        env.call_static_method(
            bridge_class()?,
            "notifyConfigPath",
            "(Ljava/lang/String;)V",
            &[JValue::from(&s)],
        )?;
        Ok(())
    });
}

pub(crate) fn call_read_clipboard() -> Result<String, String> {
    with_env(|env| {
        let obj = env
            .call_static_method(
                bridge_class()?,
                "readClipboardText",
                "()Ljava/lang/String;",
                &[],
            )?
            .l()?;
        if obj.is_null() {
            return Ok(String::new());
        }
        let jstr = JString::from(obj);
        let text: String = env.get_string(&jstr).map(|s| s.into()).unwrap_or_default();
        Ok(text)
    })
    .map_err(|e| e.to_string())
    .and_then(|text| {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            Err("clipboard empty".to_string())
        } else {
            Ok(trimmed)
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    files_dir: JString,
    density: jfloat,
    usable_w_px: jint,
    usable_h_px: jint,
    lang_tag: JString,
) -> jboolean {
    let files_dir = read_jstring(&mut env, &files_dir);
    let lang_tag = read_jstring(&mut env, &lang_tag);
    if files_dir.is_empty() {
        return JNI_FALSE;
    }
    let Ok(jvm) = env.get_java_vm() else {
        return JNI_FALSE;
    };
    let _ = JVM.set(jvm);
    let Ok(class) = env.find_class("com/hakimi/pet/PetBridge") else {
        return JNI_FALSE;
    };
    let Ok(global) = env.new_global_ref(class) else {
        return JNI_FALSE;
    };
    let _ = BRIDGE_CLASS.set(global);

    let host: Arc<dyn Host> = Arc::new(JniHost);
    let controller = match AndroidController::new(
        &files_dir,
        density as f64,
        usable_w_px,
        usable_h_px,
        &lang_tag,
        host,
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[hakimi-pet] AndroidController init failed: {e}");
            return JNI_FALSE;
        }
    };
    let mut guard = APP.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(controller);
    JNI_TRUE
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeShutdown(_env: JNIEnv, _class: JClass) {
    let mut guard = APP.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut ctrl) = guard.take() {
        ctrl.shutdown();
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeSetScreenSize(
    _env: JNIEnv,
    _class: JClass,
    usable_w_px: jint,
    usable_h_px: jint,
) {
    with_controller(|c| c.set_screen_size(usable_w_px, usable_h_px));
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeTick(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    with_controller(|c| c.tick()).unwrap_or(250)
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeFrameInfo(
    env: JNIEnv,
    _class: JClass,
) -> jintArray {
    let meta = with_controller(|c| c.frame_info()).unwrap_or([0; 7]);
    match env.new_int_array(7) {
        Ok(arr) => {
            if env.set_int_array_region(&arr, 0, &meta).is_err() {
                return std::ptr::null_mut();
            }
            arr.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeRenderPixels(
    env: JNIEnv,
    _class: JClass,
    buf: JByteBuffer,
) -> jboolean {
    let Ok(ptr) = env.get_direct_buffer_address(&buf) else {
        return JNI_FALSE;
    };
    let Ok(cap) = env.get_direct_buffer_capacity(&buf) else {
        return JNI_FALSE;
    };
    if ptr.is_null() || cap == 0 {
        return JNI_FALSE;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr, cap) };
    if with_controller(|c| c.render_pixels(slice)).unwrap_or(false) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativePointerDown(
    _env: JNIEnv,
    _class: JClass,
    x: jfloat,
    y: jfloat,
) -> jint {
    with_controller(|c| c.pointer_down(x as f64, y as f64)).unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativePointerMove(
    _env: JNIEnv,
    _class: JClass,
    x: jfloat,
    y: jfloat,
) {
    with_controller(|c| c.pointer_move(x as f64, y as f64));
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeDragMove(
    _env: JNIEnv,
    _class: JClass,
    dx: jfloat,
    dy: jfloat,
) {
    with_controller(|c| c.drag_move(dx as f64, dy as f64));
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeBeginDrag(_env: JNIEnv, _class: JClass) {
    with_controller(|c| c.begin_drag());
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeEndDrag(_env: JNIEnv, _class: JClass) {
    with_controller(|c| c.end_drag());
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativePointerUp(
    _env: JNIEnv,
    _class: JClass,
    x: jfloat,
    y: jfloat,
) {
    with_controller(|c| c.pointer_up(x as f64, y as f64));
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativePointerCancel(
    _env: JNIEnv,
    _class: JClass,
) {
    with_controller(|c| c.pointer_cancel());
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeLongPress(_env: JNIEnv, _class: JClass) {
    with_controller(|c| c.long_press());
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeScroll(
    _env: JNIEnv,
    _class: JClass,
    dy: jfloat,
) {
    with_controller(|c| c.scroll(dy));
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeOutsideTouch(
    _env: JNIEnv,
    _class: JClass,
) {
    with_controller(|c| c.outside_touch());
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeSetMediaPlaying(
    _env: JNIEnv,
    _class: JClass,
    playing: jboolean,
) {
    with_controller(|c| c.set_media_playing(playing != JNI_FALSE));
}

#[no_mangle]
pub extern "system" fn Java_com_hakimi_pet_PetNative_nativeSetClipboardResult(
    mut env: JNIEnv,
    _class: JClass,
    kind: jint,
    text: JString,
    cancelled: jboolean,
) {
    let raw = read_jstring(&mut env, &text);
    let result = if cancelled != JNI_FALSE || raw.trim().is_empty() {
        Err("cancelled".to_string())
    } else {
        Ok(raw)
    };
    with_controller(|c| c.clipboard_result(kind, result));
}
