package app.isora.browser;

import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteOpenHelper;
import java.util.ArrayList;
import java.util.List;

/** Bookmarks and history, on this telephone only. */
final class Store extends SQLiteOpenHelper {
    static final String HISTORY = "history", MARKS = "marks";
    private static final int KEPT = 5000;

    static final class Entry {
        final String url, title;
        final long time;
        Entry(String url, String title, long time) { this.url = url; this.title = title; this.time = time; }
        String name() { return title == null || title.isEmpty() ? url : title; }
    }

    Store(Context c) { super(c, "isora.db", null, 1); }

    @Override public void onCreate(SQLiteDatabase d) {
        for (String t : new String[]{HISTORY, MARKS}) {
            d.execSQL("CREATE TABLE " + t + " (url TEXT PRIMARY KEY, title TEXT, time INTEGER)");
            d.execSQL("CREATE INDEX " + t + "_time ON " + t + " (time)");
        }
    }

    @Override public void onUpgrade(SQLiteDatabase d, int from, int to) {}

    synchronized void put(String table, String url, String title) {
        ContentValues v = new ContentValues();
        v.put("url", url);
        v.put("title", title);
        v.put("time", System.currentTimeMillis());
        SQLiteDatabase d = getWritableDatabase();
        d.insertWithOnConflict(table, null, v, SQLiteDatabase.CONFLICT_REPLACE);
        if (table.equals(HISTORY)) d.execSQL("DELETE FROM history WHERE time < (SELECT time FROM history ORDER BY time DESC LIMIT 1 OFFSET " + KEPT + ")");
    }

    synchronized void remove(String table, String url) { getWritableDatabase().delete(table, "url = ?", new String[]{url}); }

    synchronized void clear(String table) { getWritableDatabase().delete(table, null, null); }

    synchronized boolean has(String table, String url) {
        try (Cursor c = getReadableDatabase().rawQuery("SELECT 1 FROM " + table + " WHERE url = ?", new String[]{url})) { return c.moveToFirst(); }
    }

    /** The newest first; `text` filters by title or address if it is not empty. */
    synchronized List<Entry> list(String table, String text, int limit) {
        String like = "%" + text.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%";
        List<Entry> out = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery("SELECT url, title, time FROM " + table + " WHERE url LIKE ? ESCAPE '\\' OR title LIKE ? ESCAPE '\\' ORDER BY time DESC LIMIT " + limit, new String[]{like, like})) {
            while (c.moveToNext()) out.add(new Entry(c.getString(0), c.getString(1), c.getLong(2)));
        }
        return out;
    }
}
