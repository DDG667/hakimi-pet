package com.hakimi.pet

import android.app.Activity
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView

class InputDialogActivity : Activity() {

    companion object {
        const val EXTRA_KIND = "kind"
    }

    private var handled = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val kind = intent.getIntExtra(EXTRA_KIND, 0)
        PetBridge.inputDialogOpen = true
        PetBridge.tickRequester?.invoke()
        val density = resources.displayMetrics.density
        fun dp(v: Int) = (v * density).toInt()

        val title = when (kind) {
            0 -> "粘贴 API Key 或 Base URL"
            1 -> "粘贴模型名称"
            else -> "输入追问内容"
        }

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(18), dp(20), dp(14))
            background = GradientDrawable().apply {
                setColor(Color.parseColor("#1A1D2C"))
                cornerRadius = dp(20).toFloat()
                setStroke(dp(1), Color.parseColor("#7AA2F7"))
            }
        }
        val titleView = TextView(this).apply {
            text = title
            textSize = 17f
            setTextColor(Color.parseColor("#E6ECFF"))
            setPadding(0, 0, 0, dp(10))
        }
        val edit = EditText(this).apply {
            setTextColor(Color.parseColor("#E6ECFF"))
            setHintTextColor(Color.parseColor("#9AA5CE"))
            hint = "支持多行"
            textSize = 15f
            minLines = 2
            maxLines = 6
            inputType = InputType.TYPE_CLASS_TEXT or
                InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            background = GradientDrawable().apply {
                setColor(Color.parseColor("#24283B"))
                cornerRadius = dp(12).toFloat()
                setStroke(dp(1), Color.parseColor("#4A5A8C"))
            }
            setPadding(dp(12), dp(10), dp(12), dp(10))
        }
        val clip = PetBridge.readClipboardText()
        if (!clip.isNullOrBlank()) {
            edit.setText(clip)
            edit.setSelection(edit.text.length)
        }

        val buttons = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.END
            setPadding(0, dp(12), 0, 0)
        }
        val cancel = Button(this).apply {
            text = "取消"
            setTextColor(Color.parseColor("#9AA5CE"))
            background = GradientDrawable().apply {
                setColor(Color.parseColor("#24283B"))
                cornerRadius = dp(14).toFloat()
            }
        }
        val ok = Button(this).apply {
            text = "确定"
            setTextColor(Color.parseColor("#1A1D2C"))
            background = GradientDrawable().apply {
                setColor(Color.parseColor("#7AA2F7"))
                cornerRadius = dp(14).toFloat()
            }
        }
        buttons.addView(
            cancel,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )
        buttons.addView(
            ok,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(10)
            },
        )

        root.addView(titleView)
        root.addView(
            edit,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ),
        )
        root.addView(
            buttons,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ),
        )
        setContentView(root)
        window?.setLayout(dp(320), ViewGroup.LayoutParams.WRAP_CONTENT)
        edit.requestFocus()

        cancel.setOnClickListener { respond(kind, "", true) }
        ok.setOnClickListener { respond(kind, edit.text?.toString() ?: "", false) }
    }

    private fun respond(kind: Int, text: String, cancelled: Boolean) {
        if (handled) return
        handled = true
        PetBridge.inputDialogOpen = false
        try {
            PetNative.nativeSetClipboardResult(kind, text, cancelled)
            PetBridge.tickRequester?.invoke()
        } catch (_: Throwable) {
        }
        finish()
    }

    override fun onDestroy() {
        if (!handled) {
            handled = true
            PetBridge.inputDialogOpen = false
            PetBridge.tickRequester?.invoke()
        }
        super.onDestroy()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val kind = intent.getIntExtra(EXTRA_KIND, 0)
        respond(kind, "", true)
    }
}
