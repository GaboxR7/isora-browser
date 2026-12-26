package app.isora.browser;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The colours of the desktop and the few pieces that every screen is made of. */
final class Ui {
    static final int INK = 0xFF18171A, TOOLBAR = 0xFF29272C, FIELD = 0xFF1C1B1F, LIT = 0xFF3B383F, TEXT = 0xFFEDEAE7, SOFT = 0xFFC4BFC1, FAINT = 0xFF948E93,
        ACCENT = 0xFFE5323A, LINKED = 0xFFFF9A9E, EDGE = 0xFF413D45, PRIVATE = 0xFF33171B;
    static final int FULL = ViewGroup.LayoutParams.MATCH_PARENT, WRAP = ViewGroup.LayoutParams.WRAP_CONTENT;

    private Ui() {}

    static int dp(Context c, float v) { return Math.round(v * c.getResources().getDisplayMetrics().density); }

    static GradientDrawable shape(Context c, int color, float radius, int edge) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(c, radius));
        if (edge != 0) d.setStroke(Math.max(1, dp(c, 1)), edge);
        return d;
    }

    /** Something that lights up when it is pressed. */
    static RippleDrawable pressed(Context c, int color, float radius, int edge) {
        return new RippleDrawable(ColorStateList.valueOf(0x40FFFFFF), color == 0 && edge == 0 ? null : shape(c, color, radius, edge), shape(c, 0xFFFFFFFF, radius, 0));
    }

    static TextView text(Context c, CharSequence t, float size, int color) {
        TextView v = new TextView(c);
        v.setText(t);
        v.setTextSize(size);
        v.setTextColor(color);
        return v;
    }

    static TextView line(Context c, CharSequence t, float size, int color) {
        TextView v = text(c, t, size, color);
        v.setSingleLine(true);
        v.setEllipsize(TextUtils.TruncateAt.END);
        return v;
    }

    static ImageView icon(Context c, int drawable, int label, View.OnClickListener on) {
        ImageView v = new ImageView(c);
        v.setImageResource(drawable);
        v.setScaleType(ImageView.ScaleType.CENTER);
        v.setBackground(pressed(c, 0, 24, 0));
        if (label != 0) {
            v.setContentDescription(c.getString(label));
            v.setTooltipText(c.getString(label));
        }
        v.setOnClickListener(on);
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(c, 48), dp(c, 48)));
        return v;
    }

    static LinearLayout row(Context c, View... all) {
        LinearLayout l = new LinearLayout(c);
        l.setGravity(Gravity.CENTER_VERTICAL);
        for (View v : all) l.addView(v);
        return l;
    }

    static LinearLayout column(Context c, View... all) {
        LinearLayout l = row(c, all);
        l.setOrientation(LinearLayout.VERTICAL);
        l.setGravity(Gravity.NO_GRAVITY);
        return l;
    }

    static LinearLayout.LayoutParams wide(int height) { return new LinearLayout.LayoutParams(0, height, 1); }

    static LinearLayout.LayoutParams at(int w, int h, int left, int top, int right, int bottom) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(w, h);
        p.setMargins(left, top, right, bottom);
        return p;
    }

    static FrameLayout.LayoutParams over(int w, int h, int gravity) { return new FrameLayout.LayoutParams(w, h, gravity); }

    /** The start page: the logo, the box and the sites of the desktop. */
    static View home(Context c, boolean secret, View.OnClickListener box, java.util.function.Consumer<String> open) {
        LinearLayout all = column(c);
        all.setGravity(Gravity.CENTER_HORIZONTAL);
        all.setPadding(dp(c, 20), dp(c, 40), dp(c, 20), dp(c, 32));
        ImageView logo = new ImageView(c);
        logo.setImageResource(R.drawable.logo);
        logo.setContentDescription("Isora Browser");
        all.addView(logo, at(dp(c, 208), dp(c, 122), 0, 0, 0, 0));
        TextView name = text(c, "BROWSER", 11, FAINT);
        name.setLetterSpacing(.32f);
        name.setTypeface(Typeface.create("sans-serif-light", Typeface.NORMAL));
        all.addView(name, at(WRAP, WRAP, 0, dp(c, 6), 0, dp(c, 34)));
        TextView search = line(c, c.getString(R.string.hint), 16, FAINT);
        search.setGravity(Gravity.CENTER_VERTICAL);
        search.setPadding(dp(c, 20), 0, dp(c, 20), 0);
        search.setBackground(pressed(c, TOOLBAR, 16, EDGE));
        search.setOnClickListener(box);
        all.addView(search, at(FULL, dp(c, 54), 0, 0, 0, dp(c, 28)));
        if (secret) {
            TextView note = text(c, c.getString(R.string.private_note), 14, SOFT);
            note.setLineSpacing(0, 1.3f);
            note.setGravity(Gravity.CENTER);
            all.addView(note, at(FULL, WRAP, dp(c, 12), 0, dp(c, 12), 0));
        } else {
            String[] sites = {"YouTube", "https://m.youtube.com/", "Wikipedia", "https://www.wikipedia.org/", "Gmail", "https://mail.google.com/", "GitHub", "https://github.com/",
                "BBC", "https://www.bbc.com/", "Maps", "https://www.google.com/maps", "Translate", "https://translate.google.com/", "Hacker News", "https://news.ycombinator.com/"};
            for (int r = 0; r < 2; r++) {
                LinearLayout row = row(c);
                row.setGravity(Gravity.TOP);
                for (int k = 0; k < 4; k++) {
                    int at = (r * 4 + k) * 2;
                    TextView letter = text(c, sites[at].substring(0, 1), 21, at == 0 ? 0xFFFFFFFF : TEXT);
                    letter.setGravity(Gravity.CENTER);
                    letter.setBackground(shape(c, at == 0 ? ACCENT : TOOLBAR, 16, at == 0 ? 0 : EDGE));
                    TextView under = line(c, sites[at], 12, SOFT);
                    under.setGravity(Gravity.CENTER);
                    LinearLayout tile = column(c);
                    tile.setGravity(Gravity.CENTER_HORIZONTAL);
                    tile.setPadding(0, dp(c, 8), 0, dp(c, 8));
                    tile.setBackground(pressed(c, 0, 16, 0));
                    tile.addView(letter, at(dp(c, 56), dp(c, 56), 0, 0, 0, dp(c, 8)));
                    tile.addView(under, at(FULL, WRAP, 0, 0, 0, 0));
                    tile.setContentDescription(sites[at]);
                    tile.setOnClickListener(v -> open.accept(sites[at + 1]));
                    row.addView(tile, wide(WRAP));
                }
                all.addView(row, at(FULL, WRAP, 0, 0, 0, dp(c, 4)));
            }
        }
        // On a wide screen it does not stretch.
        FrameLayout middle = new FrameLayout(c);
        int most = dp(c, 560), w = c.getResources().getDisplayMetrics().widthPixels;
        middle.addView(all, over(Math.min(most, w), WRAP, Gravity.CENTER_HORIZONTAL));
        android.widget.ScrollView s = new android.widget.ScrollView(c);
        s.setBackgroundColor(FIELD);
        s.setFillViewport(true);
        s.addView(middle);
        return s;
    }
}
