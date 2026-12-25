package com.markchess.bot;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebView;
import android.widget.Toast;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicInteger;

public class MainActivity extends Activity {
    private static final int PICK = 1, SAVE = 2;
    private WebView web;
    private ValueCallback<Uri[]> picking;
    private String saving;
    private final AtomicInteger latest = new AtomicInteger();
    // one engine thread; the search recurses deeply, so it gets a big stack
    private final ExecutorService engine = Executors.newSingleThreadExecutor(r -> new Thread(null, r, "engine", 8 << 20));

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.getSettings().setMediaPlaybackRequiresUserGesture(false);
        web.addJavascriptInterface(this, "AndroidApp");
        web.setWebChromeClient(new WebChromeClient() {
            @Override public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> callback, FileChooserParams p) {
                if (picking != null) picking.onReceiveValue(null);
                picking = callback;
                startActivityForResult(new Intent(Intent.ACTION_GET_CONTENT).setType("*/*"), PICK);
                return true;
            }
        });
        setContentView(web);
        web.loadUrl("file:///android_asset/MarkChessBot.html");
    }

    /** Same protocol as the web worker: a newer message ends the pondering loop. */
    @JavascriptInterface public void rust(int id, double ms, boolean fresh, boolean ponder, String fens) {
        int mine = latest.incrementAndGet();
        byte[] text = fens.getBytes(StandardCharsets.UTF_8);
        engine.execute(() -> {
            if (fresh) Engine.clear();
            if (ponder) {
                for (int n = 0; n < 300 && latest.get() == mine; n++) Engine.search(text, 100);
                return;
            }
            String js = "rustWorker.onmessage({data:{id:" + id + ",uci:'" + Engine.uci(Engine.search(text, ms))
                    + "',depth:" + Engine.info(0) + ",score:" + Engine.info(1) + "}})";
            runOnUiThread(() -> web.evaluateJavascript(js, null));
        });
    }

    @JavascriptInterface public void save(String name, String content) {
        saving = content;
        startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, name), SAVE);
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
        if (request == PICK && picking != null) {
            picking.onReceiveValue(uri == null ? null : new Uri[]{uri});
            picking = null;
        } else if (request == SAVE && uri != null && saving != null) {
            try (OutputStream out = getContentResolver().openOutputStream(uri)) {
                out.write(saving.getBytes(StandardCharsets.UTF_8));
            } catch (Exception e) {
                Toast.makeText(this, "Не удалось сохранить файл", Toast.LENGTH_LONG).show();
            }
        }
    }

    // Back hides the app instead of closing it, so the game is not lost
    @Override public void onBackPressed() { moveTaskToBack(true); }
}
