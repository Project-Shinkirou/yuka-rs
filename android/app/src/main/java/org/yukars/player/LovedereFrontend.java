// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import java.util.HashMap;
import java.util.Map;

/** LoveDere's own 800x600 title, name screen and message controls, from its YKS coordinates. */
final class LovedereFrontend {
    enum TitleAction { START, LOAD, SETTINGS, EXTRAS, EXIT }
    enum ToolbarAction { HIDE, SKIP, AUTO, HISTORY, SETTINGS, QUICK_SAVE, QUICK_LOAD, PREVIOUS_CHOICE, TITLE, EXIT, COMMU }
    private final Map<String, Bitmap> images = new HashMap<>();
    private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);

    static LovedereFrontend load(long session) {
        LovedereFrontend result = new LovedereFrontend();
        try {
            result.load(session, "ykg\\title\\", "ld_newtitle", 0);
            result.load(session, "ykg\\title\\", "ld_newtitle2", 0);
            result.load(session, "ykg\\title\\", "ld_newtitlebt", 10);
            result.load(session, "ykg\\title\\", "ld_namebace", 0);
            result.load(session, "ykg\\title\\", "ld_namebace1", 0);
            result.load(session, "ykg\\title\\", "ld_namebace2", 0);
            result.load(session, "ykg\\system\\option\\", "ld_ynbtn", 4);
            return result;
        } catch (RuntimeException | Error failure) { result.release(); throw failure; }
    }

    private void load(long session, String directory, String name, int count) {
        for (int sequence = count == 0 ? -1 : 0; sequence < count; sequence++) {
            Bitmap image = OriginalAssets.decode(NativeBridge.image(session, directory + name + ".ykg", sequence));
            if (image == null) throw new IllegalArgumentException("Missing LoveDere artwork: " + name);
            images.put(name + ":" + sequence, image);
        }
    }

    private void image(Canvas canvas, String name, int sequence, float x, float y) {
        canvas.drawBitmap(images.get(name + ":" + sequence), x, y, paint);
    }

    void drawTitle(Canvas canvas, float px, float py, boolean extrasUnlocked) {
        image(canvas, "ld_newtitle2", -1, 0, 0);
        image(canvas, "ld_newtitle", -1, 0, 0);
        for (int button = 0; button < 5; button++) {
            if (button == 3 && !extrasUnlocked) continue;
            int y = 280 + button * 54;
            image(canvas, "ld_newtitlebt", button + (inside(px, py, 288, y, 224, 48) ? 5 : 0), 288, y);
        }
    }

    static TitleAction titleAction(float x, float y, boolean extrasUnlocked) {
        for (int button = 0; button < 5; button++)
            if ((button != 3 || extrasUnlocked) && inside(x, y, 288, 280 + 54 * button, 224, 48))
                return TitleAction.values()[button];
        return null;
    }

    void drawNameEntry(Canvas canvas, float px, float py) { drawNameEntry(canvas, px, py, 0); }

    void drawNameEntry(Canvas canvas, float px, float py, int focusedField) {
        image(canvas, focusedField == 1 ? "ld_namebace1" : focusedField == 2 ? "ld_namebace2" : "ld_namebace", -1, 0, 0);
        if (inside(px, py, 421, 361, 122, 38)) image(canvas, "ld_ynbtn", 0, 421, 361);
        if (inside(px, py, 553, 361, 122, 38)) image(canvas, "ld_ynbtn", 1, 553, 361);
    }

    /** 0 accept, 1 cancel, -1 no button. The original has no extra reset button. */
    static int nameAction(float x, float y) {
        if (inside(x, y, 421, 361, 122, 38)) return 0;
        if (inside(x, y, 553, 361, 122, 38)) return 1;
        return -1;
    }

    static void drawWindow(Canvas canvas, OriginalAssets assets, float px, float py, boolean topMenu) {
        drawWindow(canvas, assets, px, py, topMenu, 255);
    }

    static void drawWindow(Canvas canvas, OriginalAssets assets, float px, float py, boolean topMenu, int windowAlpha) {
        drawWindow(canvas, assets, px, py, topMenu, windowAlpha, 0, 0);
    }

    static void drawWindow(Canvas canvas, OriginalAssets assets, float px, float py, boolean topMenu,
                           int windowAlpha, float windowDx, float windowDy) {
        Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
        canvas.save(); canvas.translate(windowDx, windowDy);
        paint.setAlpha(Math.max(0, Math.min(255, windowAlpha)));
        canvas.drawBitmap(assets.bitmap("ld_window", -1), 0, 408, paint);
        paint.setAlpha(255);
        for (int button = 0; button < 5; button++) {
            int y = 454 + 27 * button;
            boolean hovered = inside(px - windowDx, py - windowDy, 754, y, 25, 25);
            canvas.drawBitmap(assets.bitmap("ld_winbt", button + (hovered ? 5 : 0)), 754, y, paint);
            if (hovered) canvas.drawBitmap(assets.bitmap("ld_winalt", button), 601, 420, paint);
        }
        canvas.restore();
        canvas.drawBitmap(assets.bitmap("ld_optalt0", -1), 770, 0, paint);
        if (topMenu) {
            canvas.drawBitmap(assets.bitmap("ld_optalt", 0), 639, 0, paint);
            for (int button = 0; button < 7; button++) {
                int y = 12 + 33 * button;
                if (inside(px, py, 639, y, 149, 22))
                    canvas.drawBitmap(assets.bitmap("ld_optbt1", button), 638, y, paint);
            }
        }
    }

    static ToolbarAction toolbarAction(float x, float y, boolean topMenu) {
        for (int button = 0; button < 5; button++)
            if (inside(x, y, 754, 454 + 27 * button, 25, 25)) return ToolbarAction.values()[button];
        if (!topMenu) return null;
        ToolbarAction[] actions = {ToolbarAction.QUICK_SAVE, ToolbarAction.QUICK_LOAD, ToolbarAction.SETTINGS,
            ToolbarAction.PREVIOUS_CHOICE, ToolbarAction.TITLE, ToolbarAction.EXIT, ToolbarAction.COMMU};
        for (int button = 0; button < actions.length; button++)
            if (inside(x, y, 639, 12 + 33 * button, 149, 22)) return actions[button];
        return null;
    }

    void release() {
        for (Bitmap bitmap : images.values()) bitmap.recycle();
        images.clear();
    }

    static boolean inside(float x, float y, float left, float top, float width, float height) {
        return x >= left && y >= top && x < left + width && y < top + height;
    }
}
