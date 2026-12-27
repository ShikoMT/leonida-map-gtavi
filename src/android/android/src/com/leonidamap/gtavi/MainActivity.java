package com.leonidamap.gtavi;

import android.app.Activity;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.MediaStore;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Display;
import android.view.DisplayCutout;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputConnectionWrapper;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Calendar;

public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("leonida_map_android");
    }

    private static final String TEST_APP = "com.leonidamap.nativa.prueba";
    private static final int REQ_PICK_PHOTO = 1001;
    private static final int REQ_IMPORT_JSON = 1002;
    private static final int REQ_EXPORT_JSON = 1003;

    private EditText imeEdit;
    private boolean syncingFromNative = false;
    private OnBackInvokedCallback backCallback;
    private String pendingExportJson = null;

    private native void nativeOnInit(String filesDir, String benchMode, String screenPreset, String progressFile);
    private static native void nativeOnBenchIntent(String benchMode);
    private static native void nativeOnScreenIntent(String screenPreset);
    private static native void nativeOnDisplayHz(float hz);
    private static native void nativeOnInsets(
            int left, int top, int right, int bottom, int imeBottom, boolean imeVisible,
            int rowLeft, int rowRight);
    private static native void nativeOnImeText(String text, boolean submitted);
    private static native boolean nativeOnBackPressed();
    private static native void nativeOnPhotoPicked(byte[] bytes);
    private static native void nativeOnImportJson(String json);
    private static native void nativeOnExportResult(boolean ok);
    static native void nativeOnPreviousProgress(String json);
    static native void nativeOnUpdate(int kind, String text, int pct);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // The test options only exist in the test app
        // Only the options are dropped: NativeActivity needs the component to know what to open
        if (!TEST_APP.equals(getPackageName())) setIntent(new Intent(Intent.ACTION_MAIN).setComponent(getComponentName()));
        Intent it = getIntent();
        String bench = it != null ? it.getStringExtra("bench") : null;
        String screenPreset = it != null ? it.getStringExtra("screen") : null;
        String progressFile = it != null ? it.getStringExtra("progress_file") : null;
        String updateUrl = it != null ? it.getStringExtra("update_url") : null;
        if (updateUrl != null && TEST_APP.equals(getPackageName())) Updater.base = updateUrl;
        nativeOnInit(getFilesDir().getAbsolutePath(), bench, screenPreset, progressFile);

        super.onCreate(savedInstanceState);

        reportDisplayHz();
        if (bench != null && !bench.isEmpty()) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }
        applyOrientFromIntent(it);
        setupEdgeToEdge();
        setupHiddenImeInput();
        setupBackHandler();
        PreviousProgress.read(this);
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        updateStatusBar();
        reportDisplayHz();
    }

    @SuppressWarnings("deprecation")
    private void reportDisplayHz() {
        float hz = 60.0f;
        try {
            Display d = (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R)
                    ? getDisplay()
                    : getWindowManager().getDefaultDisplay();
            if (d != null) {
                float r = d.getRefreshRate();
                if (r >= 30.0f && r <= 240.0f) {
                    hz = r;
                }
            }
        } catch (Throwable ignored) {}
        nativeOnDisplayHz(hz);
    }

    private void applyOrientFromIntent(Intent intent) {
        if (intent == null) return;
        String orient = intent.getStringExtra("orient");
        if ("land".equals(orient)) {
            setRequestedOrientation(android.content.pm.ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE);
        } else if ("port".equals(orient)) {
            setRequestedOrientation(android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT);
        } else if ("auto".equals(orient)) {
            setRequestedOrientation(android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (!TEST_APP.equals(getPackageName())) return;
        setIntent(intent);
        if (intent != null) {
            String bench = intent.getStringExtra("bench");
            if (bench != null && !bench.isEmpty()) {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                nativeOnBenchIntent(bench);
            }
            String screenPreset = intent.getStringExtra("screen");
            if (screenPreset != null && !screenPreset.isEmpty()) {
                nativeOnScreenIntent(screenPreset);
            }
            applyOrientFromIntent(intent);
        }
    }

    private void setupEdgeToEdge() {
        Window w = getWindow();
        w.setStatusBarColor(Color.TRANSPARENT);
        w.setNavigationBarColor(Color.TRANSPARENT);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            WindowManager.LayoutParams lp = w.getAttributes();
            lp.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            w.setAttributes(lp);
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            w.setDecorFitsSystemWindows(false);
        } else {
            w.getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }

        View decor = w.getDecorView();
        decor.setOnApplyWindowInsetsListener((v, insets) -> {
            int l = 0, t = 0, r = 0, b = 0, imeB = 0;
            boolean imeVis = false;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                Insets bars = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                l = bars.left;
                t = bars.top;
                r = bars.right;
                b = bars.bottom;
                Insets ime = insets.getInsets(WindowInsets.Type.ime());
                imeB = ime.bottom;
                imeVis = insets.isVisible(WindowInsets.Type.ime());
            } else {
                l = insets.getSystemWindowInsetLeft();
                t = insets.getSystemWindowInsetTop();
                r = insets.getSystemWindowInsetRight();
                b = insets.getSystemWindowInsetBottom();
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                    DisplayCutout cut = insets.getDisplayCutout();
                    if (cut != null) {
                        l = Math.max(l, cut.getSafeInsetLeft());
                        t = Math.max(t, cut.getSafeInsetTop());
                        r = Math.max(r, cut.getSafeInsetRight());
                        b = Math.max(b, cut.getSafeInsetBottom());
                    }
                }
            }
            // Side space the top row really needs: a camera hole further down does not get in its way
            int rowL = l, rowR = r;
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                Insets sys = insets.getInsets(WindowInsets.Type.systemBars());
                float rowH = 56.0f * getResources().getDisplayMetrics().density;
                boolean hitL = false, hitR = false;
                DisplayCutout cut = insets.getDisplayCutout();
                if (cut != null) {
                    for (android.graphics.Rect q : cut.getBoundingRects()) {
                        if (q.top >= rowH) continue;
                        if (q.centerX() < v.getWidth() / 2) hitL = true; else hitR = true;
                    }
                }
                if (!hitL) rowL = sys.left;
                if (!hitR) rowR = sys.right;
            }
            nativeOnInsets(l, t, r, b, imeB, imeVis, rowL, rowR);
            return insets;
        });
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            // Each edge has an arrow (filters, round buttons): not a system "back" there
            decor.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
                float d = getResources().getDisplayMetrics().density;
                int w40 = (int) (40 * d);
                int tab = (b - t) - (int) (180 * d), th = (int) (90 * d);
                v.setSystemGestureExclusionRects(java.util.Arrays.asList(
                        new android.graphics.Rect(0, (b - t) / 2 - th, w40, (b - t) / 2 + th),
                        new android.graphics.Rect(r - l - w40, tab - th, r - l, tab + th)));
            });
        }
        decor.requestApplyInsets();
        decor.post(this::updateStatusBar);
    }

    /** Landscape is short: hide the status bar there (swipe from the top edge shows it). */
    private void updateStatusBar() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return;
        android.view.WindowInsetsController c = getWindow().getInsetsController();
        if (c == null) return;
        if (getResources().getConfiguration().orientation
                == android.content.res.Configuration.ORIENTATION_LANDSCAPE) {
            c.setSystemBarsBehavior(
                    android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            c.hide(WindowInsets.Type.statusBars());
        } else {
            c.show(WindowInsets.Type.statusBars());
        }
    }

    private void setupHiddenImeInput() {
        imeEdit = new EditText(this) {
            @Override
            public InputConnection onCreateInputConnection(EditorInfo out) {
                InputConnection c = super.onCreateInputConnection(out);
                if (c == null) return null;
                // Some keyboards delete by sending a key, and NativeActivity keeps every key for itself:
                // it goes straight to the text instead
                return new InputConnectionWrapper(c, true) {
                    @Override
                    public boolean sendKeyEvent(KeyEvent e) {
                        return dispatchKeyEvent(e);
                    }
                };
            }
        };
        imeEdit.setSingleLine(true);
        imeEdit.setInputType(InputType.TYPE_CLASS_TEXT);
        imeEdit.setImeOptions(EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        imeEdit.setBackgroundColor(Color.TRANSPARENT);
        imeEdit.setTextColor(Color.TRANSPARENT);
        imeEdit.setHighlightColor(Color.TRANSPARENT);
        imeEdit.setCursorVisible(false);
        imeEdit.setPadding(0, 0, 0, 0);

        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(2, 2);
        lp.leftMargin = 0;
        lp.topMargin = 0;
        ViewGroup content = findViewById(android.R.id.content);
        if (content != null) {
            content.addView(imeEdit, lp);
        }

        imeEdit.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                if (!syncingFromNative) {
                    nativeOnImeText(s != null ? s.toString() : "", false);
                }
            }
        });

        imeEdit.setOnEditorActionListener((v, actionId, event) -> {
            if (actionId == EditorInfo.IME_ACTION_SEARCH
                    || actionId == EditorInfo.IME_ACTION_DONE
                    || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                        && event.getAction() == KeyEvent.ACTION_DOWN)) {
                String txt = imeEdit.getText() != null ? imeEdit.getText().toString() : "";
                nativeOnImeText(txt, true);
                hideKeyboardFromNative();
                return true;
            }
            return false;
        });
    }

    private void setupBackHandler() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            backCallback = () -> {
                if (!nativeOnBackPressed()) {
                    finish();
                }
            };
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, backCallback);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        Updater.resumed(this);
    }

    @Override
    protected void onPause() {
        Updater.paused();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && backCallback != null) {
            getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(backCallback);
        }
        super.onDestroy();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (!nativeOnBackPressed()) {
            super.onBackPressed();
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != Activity.RESULT_OK || data == null || data.getData() == null) {
            if (requestCode == REQ_EXPORT_JSON) {
                pendingExportJson = null;
            }
            return;
        }
        Uri uri = data.getData();
        if (requestCode == REQ_PICK_PHOTO) {
            try (InputStream is = getContentResolver().openInputStream(uri)) {
                if (is != null) {
                    byte[] bytes = readAllBytesCapped(is, 20 * 1024 * 1024);
                    if (bytes != null && bytes.length > 0) {
                        nativeOnPhotoPicked(bytes);
                    }
                }
            } catch (Throwable ignored) {}
        } else if (requestCode == REQ_IMPORT_JSON) {
            try (InputStream is = getContentResolver().openInputStream(uri)) {
                if (is != null) {
                    byte[] bytes = readAllBytesCapped(is, 8 * 1024 * 1024);
                    if (bytes != null && bytes.length > 0) {
                        nativeOnImportJson(new String(bytes, StandardCharsets.UTF_8));
                    }
                }
            } catch (Throwable ignored) {}
        } else if (requestCode == REQ_EXPORT_JSON) {
            boolean ok = false;
            String payload = pendingExportJson;
            pendingExportJson = null;
            if (payload != null) {
                try (OutputStream os = getContentResolver().openOutputStream(uri, "wt")) {
                    if (os != null) {
                        os.write(payload.getBytes(StandardCharsets.UTF_8));
                        os.flush();
                        ok = true;
                    }
                } catch (Throwable ignored) {}
            }
            nativeOnExportResult(ok);
        }
    }

    private static byte[] readAllBytesCapped(InputStream is, int maxBytes) throws java.io.IOException {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        byte[] buf = new byte[16384];
        int total = 0;
        int n;
        while ((n = is.read(buf)) > 0) {
            total += n;
            if (total > maxBytes) {
                return null;
            }
            bos.write(buf, 0, n);
        }
        return bos.toByteArray();
    }

    // ---- Called from Rust via JNI ----

    public String deviceName() {
        String n = android.provider.Settings.Global.getString(getContentResolver(), "device_name");
        return n != null && !n.trim().isEmpty() ? n : android.os.Build.MODEL;
    }

    public void showKeyboardFromNative(final String currentText) {
        runOnUiThread(() -> {
            if (imeEdit == null) return;
            syncingFromNative = true;
            String t = currentText != null ? currentText : "";
            imeEdit.setText(t);
            imeEdit.setSelection(t.length());
            syncingFromNative = false;
            imeEdit.setFocusable(true);
            imeEdit.setFocusableInTouchMode(true);
            imeEdit.requestFocus();
            imeEdit.post(() -> {
                InputMethodManager imm =
                        (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm != null) {
                    imm.showSoftInput(imeEdit, InputMethodManager.SHOW_IMPLICIT);
                }
            });
        });
    }

    public void syncKeyboardTextFromNative(final String currentText) {
        runOnUiThread(() -> {
            if (imeEdit == null) return;
            syncingFromNative = true;
            String t = currentText != null ? currentText : "";
            imeEdit.setText(t);
            imeEdit.setSelection(t.length());
            syncingFromNative = false;
        });
    }

    public void hideKeyboardFromNative() {
        runOnUiThread(() -> {
            if (imeEdit == null) return;
            imeEdit.setFocusable(false);
            imeEdit.clearFocus();
            InputMethodManager imm =
                    (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.hideSoftInputFromWindow(imeEdit.getWindowToken(), 0);
            }
        });
    }

    public void hapticFromNative(final boolean longPress) {
        runOnUiThread(() -> {
            try {
                View v = getWindow() != null ? getWindow().getDecorView() : null;
                if (v != null) {
                    int code = longPress
                            ? HapticFeedbackConstants.LONG_PRESS
                            : HapticFeedbackConstants.CONTEXT_CLICK;
                    // Respects Android system haptic feedback setting (no FLAG_IGNORE_GLOBAL_SETTING!)
                    v.performHapticFeedback(code);
                }
            } catch (Throwable ignored) {}
        });
    }

    public void pickPhotoFromNative() {
        runOnUiThread(() -> {
            try {
                Intent intent;
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent = new Intent(MediaStore.ACTION_PICK_IMAGES);
                    intent.setType("image/*");
                } else {
                    intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("image/*");
                }
                startActivityForResult(intent, REQ_PICK_PHOTO);
            } catch (Throwable ignored) {}
        });
    }

    public void pickImportJsonFromNative() {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                String[] mimes = new String[]{"application/json", "text/plain", "application/octet-stream"};
                intent.putExtra(Intent.EXTRA_MIME_TYPES, mimes);
                startActivityForResult(intent, REQ_IMPORT_JSON);
            } catch (Throwable ignored) {}
        });
    }

    public void exportProgressJsonFromNative(final String jsonContent) {
        runOnUiThread(() -> {
            try {
                pendingExportJson = jsonContent;
                Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("application/json");
                intent.putExtra(Intent.EXTRA_TITLE, "progreso_leonida.json");
                startActivityForResult(intent, REQ_EXPORT_JSON);
            } catch (Throwable ignored) {
                pendingExportJson = null;
            }
        });
    }

    public void copyToClipboardFromNative(final String text) {
        runOnUiThread(() -> {
            try {
                ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) {
                    cm.setPrimaryClip(ClipData.newPlainText("Leonida Map", text));
                }
            } catch (Throwable ignored) {}
        });
    }

    public void checkUpdateFromNative() {
        Updater.check();
    }

    public void installUpdateFromNative() {
        runOnUiThread(() -> Updater.install(this));
    }

    public void openUrlFromNative(final String url) {
        runOnUiThread(() -> {
            try {
                Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                startActivity(i);
            } catch (Throwable ignored) {}
        });
    }

    public int getLocalHourMinuteFromNative() {
        Calendar c = Calendar.getInstance();
        return c.get(Calendar.HOUR_OF_DAY) * 60 + c.get(Calendar.MINUTE);
    }
}
