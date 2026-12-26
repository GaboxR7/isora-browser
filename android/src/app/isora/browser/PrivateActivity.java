package app.isora.browser;

import android.app.ActivityManager;
import android.content.Context;
import android.os.Bundle;
import android.os.Process;
import android.view.WindowManager;
import android.webkit.CookieManager;
import android.webkit.WebStorage;
import android.webkit.WebView;
import java.io.File;

/** A window that keeps nothing. It has a process of its own, because the cookies are of the whole process. */
public class PrivateActivity extends MainActivity {
    private static final String NAME = "privado";
    private static boolean ready;
    /** One may be opened before the last one has finished closing. */
    private static int open;

    @Override protected boolean secret() { return true; }

    @Override protected void onCreate(Bundle kept) {
        if (!ready) {
            // What was left if the telephone closed it by force.
            forget(this);
            WebView.setDataDirectorySuffix(NAME);
            ready = true;
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        open++;
        super.onCreate(null);
    }

    /** For the other window: deletes what is left if there is no private one. */
    static void sweep(Context c) {
        ActivityManager m = (ActivityManager) c.getSystemService(ACTIVITY_SERVICE);
        if (m.getRunningAppProcesses() == null) return;
        for (ActivityManager.RunningAppProcessInfo p : m.getRunningAppProcesses()) if (p.processName.endsWith(":" + NAME)) return;
        forget(c);
    }

    private static void forget(Context c) {
        delete(new File(c.getDataDir(), "app_webview_" + NAME));
        delete(new File(c.getCacheDir(), "WebView_" + NAME));
        delete(new File(c.getCacheDir(), "org.chromium.android_webview_" + NAME));
    }

    private static void delete(File f) {
        File[] inside = f.listFiles();
        if (inside != null) for (File i : inside) delete(i);
        f.delete();
    }

    @Override protected void onDestroy() {
        boolean over = isFinishing();
        super.onDestroy();
        open--;
        if (!over || open > 0) return;
        CookieManager.getInstance().removeAllCookies(null);
        CookieManager.getInstance().flush();
        WebStorage.getInstance().deleteAllData();
        forget(this);
        Process.killProcess(Process.myPid());
    }
}
