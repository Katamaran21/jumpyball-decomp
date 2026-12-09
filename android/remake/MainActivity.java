package org.jumpyball.remake;

import android.app.Activity;
import android.net.Uri;
import android.os.Bundle;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.util.Collections;

public final class MainActivity extends Activity {
    private static final String HOST = "appassets.androidplatform.net";
    private WebView view;

    @Override public void onCreate(Bundle savedState) {
        super.onCreate(savedState);
        view = new WebView(this);
        WebSettings settings = view.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMediaPlaybackRequiresUserGesture(true);
        view.setWebViewClient(new WebViewClient() {
            @Override public WebResourceResponse shouldInterceptRequest(WebView webView, WebResourceRequest request) {
                Uri url = request.getUrl();
                if (!"https".equals(url.getScheme()) || !HOST.equals(url.getHost())) return missing();
                String path = url.getPath();
                if (path == null || !path.startsWith("/game/")) return missing();
                String file = path.substring("/game/".length());
                if (!file.matches("[a-z0-9_.]+") || file.contains("..")) return missing();
                String mime = file.endsWith(".wasm") ? "application/wasm"
                    : file.endsWith(".js") ? "text/javascript"
                    : file.endsWith(".css") ? "text/css"
                    : file.endsWith(".wav") ? "audio/wav" : "text/html";
                try {
                    return new WebResourceResponse(mime, "UTF-8", getAssets().open(file));
                } catch (IOException error) {
                    return missing();
                }
            }
        });
        setContentView(view);
        view.loadUrl("https://" + HOST + "/game/index.html");
    }

    private static WebResourceResponse missing() {
        return new WebResourceResponse("text/plain", "UTF-8", 404, "Not Found",
            Collections.emptyMap(), new ByteArrayInputStream(new byte[0]));
    }

    @Override protected void onPause() {
        view.onPause();
        super.onPause();
    }

    @Override protected void onResume() {
        super.onResume();
        view.onResume();
    }

    @Override public void onBackPressed() {
        view.evaluateJavascript("Boolean(window.jumpyballBack && window.jumpyballBack())", result -> {
            if ("false".equals(result)) finish();
        });
    }

    @Override protected void onDestroy() {
        view.destroy();
        super.onDestroy();
    }
}
