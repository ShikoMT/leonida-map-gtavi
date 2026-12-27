package com.leonidamap.gtavi;

import android.app.Activity;
import android.util.Base64;
import android.util.Log;
import android.webkit.JavascriptInterface;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.io.File;
import java.io.FileOutputStream;

/**
 * Up to 2.0.0 the app was a web page and kept the user's progress in the browser storage.
 * The first time after updating, that storage is read (never changed) and handed to the app.
 * With a clean install nothing of this runs.
 */
final class PreviousProgress {
    private static final String TAG = "LeonidaPrevio";
    private static final String PAGE = "https://appassets.androidplatform.net/ui/index.html";
    private static final String DONE = "progreso_anterior_listo";

    private static final String READ = "(function(){"
            + "function g(k){try{return localStorage.getItem(k);}catch(e){return null;}}"
            + "function j(k,d){try{var v=JSON.parse(g(k));return v==null?d:v;}catch(e){return d;}}"
            + "var any=['gtavi_found_v1','gtavi_map_markers','gtavi_notes_v1','gtavi_cats_v2','leonida_lang'].some(function(k){return g(k)!=null;});"
            + "var o={found:j('gtavi_found_v1',[]),cats:j('gtavi_cats_v2',[]),sfOff:j('gtavi_sf_off_v1',[]),"
            + "markers:j('gtavi_map_markers',[]),notes:j('gtavi_notes_v1',{}),hideFound:g('gtavi_hide_found_v1')!=='0',"
            + "todMode:g('gtavi_tod_mode_v1')||'auto',lang:g('leonida_lang')||'es',"
            + "splashEnabled:g('leonida_splash')!=='off',perfMode:g('leonida_perf')==='on'};"
            + "var s=g('leonida_lan_server');if(s)o.pcAddress=s.replace(/^https?:\\/\\//,'').replace(/\\/+$/,'');"
            + "var works=true;try{localStorage.length;}catch(e){works=false;}"
            + "function end(){if(works)Previo.done(any?JSON.stringify(o):'');}"
            + "try{var r=indexedDB.open('gtavi_media_v1',1);"
            + "r.onupgradeneeded=function(){r.result.createObjectStore('photos');};r.onerror=end;"
            + "r.onsuccess=function(){try{var c=r.result.transaction('photos','readonly').objectStore('photos').openCursor();"
            + "c.onerror=end;c.onsuccess=function(){var q=c.result;if(!q){end();return;}"
            + "try{Previo.photo(String(q.key),String(q.value));}catch(e){}q.continue();};}catch(e){end();}};"
            + "}catch(e){end();}})();";

    static void read(Activity act) {
        File files = act.getFilesDir();
        if (new File(files, DONE).exists() || !new File(act.getDataDir(), "app_webview").isDirectory()) return;
        try {
            WebView web = new WebView(act);
            web.getSettings().setJavaScriptEnabled(true);
            web.getSettings().setDomStorageEnabled(true);
            web.getSettings().setBlockNetworkLoads(true);
            web.addJavascriptInterface(new Bridge(act, web, files), "Previo");
            web.setWebViewClient(new WebViewClient() {
                @Override
                public void onPageFinished(WebView v, String url) {
                    v.evaluateJavascript(READ, null);
                }
            });
            web.loadDataWithBaseURL(PAGE, "<html><body></body></html>", "text/html", "utf-8", null);
        } catch (Throwable t) {
            Log.w(TAG, "no se pudo leer", t);
        }
    }

    private static final class Bridge {
        private final Activity act;
        private final WebView web;
        private final File files;
        private boolean ended = false;

        Bridge(Activity act, WebView web, File files) {
            this.act = act;
            this.web = web;
            this.files = files;
        }

        /** One photo of the user: a "data:image/jpeg;base64,..." text. */
        @JavascriptInterface
        public void photo(String id, String data) {
            int comma = data.indexOf(',');
            if (comma < 0) return;
            File dir = new File(files, "user_photos");
            File to = new File(dir, id.replaceAll("[^A-Za-z0-9_-]", "_") + ".jpg");
            if (to.exists() || !(dir.isDirectory() || dir.mkdirs())) return;
            File tmp = new File(dir, to.getName() + ".tmp");
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(Base64.decode(data.substring(comma + 1), Base64.DEFAULT));
            } catch (Throwable t) {
                tmp.delete();
                return;
            }
            tmp.renameTo(to);
        }

        @JavascriptInterface
        public void done(String json) {
            synchronized (this) {
                if (ended) return;
                ended = true;
            }
            if (json != null && !json.isEmpty()) {
                MainActivity.nativeOnPreviousProgress(json);
            } else {
                try {
                    new File(files, DONE).createNewFile();
                } catch (Throwable ignored) {}
            }
            act.runOnUiThread(web::destroy);
        }
    }
}
