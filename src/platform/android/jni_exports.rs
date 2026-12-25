use super::bridge::{
    get_providers_json, get_sprite_png, init_global, list_packs_json, test_ai_connection_global,
    validate_pack_json, with_runtime,
};
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jfloat, jint, jlong, jstring};
use jni::JNIEnv;
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn clear_pending_exception(env: &JNIEnv<'_>) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
}

fn read_jstring(env: &mut JNIEnv<'_>, s: JString<'_>) -> Result<String, String> {
    if s.is_null() {
        return Ok(String::new());
    }
    match env.get_string(&s) {
        Ok(js) => Ok(js.into()),
        Err(e) => {
            clear_pending_exception(env);
            Err(format!("JNI get_string failed: {e}"))
        }
    }
}

fn read_opt_jstring(env: &mut JNIEnv<'_>, s: JString<'_>) -> Option<String> {
    if s.is_null() {
        return None;
    }
    match env.get_string(&s) {
        Ok(js) => {
            let st: String = js.into();
            if st.trim().is_empty() {
                None
            } else {
                Some(st)
            }
        }
        Err(_) => {
            clear_pending_exception(env);
            None
        }
    }
}

fn to_jstring(env: &JNIEnv<'_>, s: &str) -> jstring {
    match env.new_string(s) {
        Ok(js) => js.into_raw(),
        Err(_) => {
            clear_pending_exception(env);
            std::ptr::null_mut()
        }
    }
}

fn guard_json(env: &JNIEnv<'_>, f: impl FnOnce() -> String) -> jstring {
    let out = match catch_unwind(AssertUnwindSafe(f)) {
        Ok(s) => s,
        Err(_) => json!({ "ok": false, "error": "internal rust panic" }).to_string(),
    };
    to_jstring(env, &out)
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeInit(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    config_dir: JString<'_>,
    active_pack_id: JString<'_>,
) -> jstring {
    let dir = match read_jstring(&mut env, config_dir) {
        Ok(s) => s,
        Err(e) => return to_jstring(&env, &json!({ "ok": false, "error": e }).to_string()),
    };
    let pack = read_opt_jstring(&mut env, active_pack_id);
    guard_json(&env, || match init_global(&dir, pack.as_deref()) {
        Ok(snap) => serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string()),
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeOnPointerEvent(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    kind: jint,
    x: jfloat,
    y: jfloat,
) -> jstring {
    guard_json(&env, || {
        match with_runtime(|rt| rt.on_pointer_event(kind, x, y)) {
            Ok(snap) => serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string()),
            Err(err) => json!({ "ok": false, "error": err }).to_string(),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeTick(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
    dt_ms: jlong,
) -> jstring {
    guard_json(&env, || match with_runtime(|rt| rt.tick(dt_ms)) {
        Ok(snap) => serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string()),
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeGetSpritePng<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    mood: JString<'local>,
    variant_index: jint,
) -> JByteArray<'local> {
    let mood_str = read_jstring(&mut env, mood).unwrap_or_else(|_| "wink".to_string());
    let idx = variant_index.max(0) as usize;
    let bytes =
        catch_unwind(AssertUnwindSafe(|| get_sprite_png(&mood_str, idx))).unwrap_or_default();
    match env.byte_array_from_slice(&bytes) {
        Ok(arr) => arr,
        Err(_) => {
            clear_pending_exception(&env);
            JByteArray::default()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeSendUserMessage(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    text: JString<'_>,
) -> jstring {
    let msg = match read_jstring(&mut env, text) {
        Ok(s) => s,
        Err(e) => return to_jstring(&env, &json!({ "ok": false, "error": e }).to_string()),
    };
    guard_json(&env, || {
        match with_runtime(|rt| rt.send_user_message(&msg)) {
            Ok(Ok(id)) => json!({ "ok": true, "id": id }).to_string(),
            Ok(Err(err)) | Err(err) => json!({ "ok": false, "error": err }).to_string(),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativePollReply(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    guard_json(&env, || match with_runtime(|rt| rt.poll_reply()) {
        Ok(Some(ev)) => serde_json::to_string(&ev).unwrap_or_else(|_| "".to_string()),
        Ok(None) | Err(_) => String::new(),
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeTestAiConnection(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    guard_json(&env, || match test_ai_connection_global() {
        Ok(v) => v.to_string(),
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeListPacks(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    guard_json(&env, list_packs_json)
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeSelectPack(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    pack_id: JString<'_>,
) -> jstring {
    let id = match read_jstring(&mut env, pack_id) {
        Ok(s) => s,
        Err(e) => return to_jstring(&env, &json!({ "ok": false, "error": e }).to_string()),
    };
    guard_json(&env, || match with_runtime(|rt| rt.select_pack(&id)) {
        Ok(v) => v.to_string(),
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeValidatePack(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    path: JString<'_>,
) -> jstring {
    let p = match read_jstring(&mut env, path) {
        Ok(s) => s,
        Err(e) => {
            return to_jstring(
                &env,
                &json!({ "valid": false, "errors": [e], "warnings": [] }).to_string(),
            )
        }
    };
    guard_json(&env, || validate_pack_json(&p))
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeResetMemory(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    pack_id: JString<'_>,
) -> jstring {
    let id = read_opt_jstring(&mut env, pack_id);
    guard_json(&env, || {
        match with_runtime(|rt| rt.reset_memory(id.as_deref())) {
            Ok(v) => v.to_string(),
            Err(err) => json!({ "ok": false, "error": err }).to_string(),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeGetConfig(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    guard_json(&env, || match with_runtime(|rt| rt.get_config_json()) {
        Ok(s) => s,
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeUpdateConfig(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    patch_json: JString<'_>,
) -> jstring {
    let patch = match read_jstring(&mut env, patch_json) {
        Ok(s) => s,
        Err(e) => return to_jstring(&env, &json!({ "ok": false, "error": e }).to_string()),
    };
    guard_json(&env, || {
        match with_runtime(|rt| rt.update_config_json(&patch)) {
            Ok(v) => v.to_string(),
            Err(err) => json!({ "ok": false, "error": err }).to_string(),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_dev_cplus_hakimi_pet_core_HakimiNative_nativeGetProviders(
    env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    guard_json(&env, get_providers_json)
}
