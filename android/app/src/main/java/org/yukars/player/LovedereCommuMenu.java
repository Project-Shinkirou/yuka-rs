// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.graphics.Canvas;
import android.graphics.Paint;
import org.json.JSONObject;

/** Read-only acquired-word list, as in m_CommuWd/02/03/04. It never writes story flags. */
final class LovedereCommuMenu {
    private static final int[] FIRST_FLAGS = {500, 700, 800, 600};
    private static final int[] TABS = {0, 3, 2, 1, 4};
    private final OriginalSettingsAssets assets;
    private final int character;
    private final OriginalSettingsMenu.Listener listener;
    private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
    private JSONObject flags = new JSONObject();

    LovedereCommuMenu(OriginalSettingsAssets assets, int character, OriginalSettingsMenu.Listener listener) {
        if (character < 0 || character > 3) throw new IllegalArgumentException("Invalid LoveDere word-list character");
        this.assets = assets; this.character = character; this.listener = listener;
    }
    void update(JSONObject state) {
        if (state == null) return;
        JSONObject supplied = state.optJSONObject("flags");
        flags = supplied == null ? state : supplied;
    }
    void draw(Canvas canvas, float px, float py) {
        int variant = Math.max(0, Math.min(2, flags.optInt("552")));
        int suffix = character == 0 ? variant == 0 ? 2 : variant == 1 ? 1 : 3 : variant + 1;
        image(canvas, "option_cwbace" + (character + 1) + "_" + suffix, -1, 0, 0);
        for (int row = 0; row < 5; row++) {
            boolean owned = flags.optInt(Integer.toString(FIRST_FLAGS[character] + row)) == 1;
            image(canvas, "option_cwbt1", character * 5 + row + (owned ? 0 : 20), 60, 106 + 66 * row);
        }
        for (int tab = 0; tab < TABS.length; tab++) image(canvas, "option_cwbt2",
            TABS[tab] + (tab == character || LovedereMenus.hit(px, py, 30 + tab * 150, 563, 140, 31) ? 5 : 0), 30 + tab * 150, 563);
    }
    void tap(float x, float y) {
        for (int tab = 0; tab < TABS.length; tab++) if (LovedereMenus.hit(x, y, 30 + tab * 150, 563, 140, 31)) {
            if (tab == 4) listener.action(OriginalSaveMenu.Action.RETURN); else listener.page(tab + 8);
            return;
        }
    }
    int soundSlot(float x, float y, boolean hover) {
        for (int tab = 0; tab < TABS.length; tab++) if (tab != character && LovedereMenus.hit(x, y, 30 + tab * 150, 563, 140, 31)) return hover ? 102 : 100;
        return -1;
    }
    private void image(Canvas canvas, String name, int sequence, float x, float y) {
        canvas.drawBitmap(assets.bitmap(name, sequence), x, y, paint);
    }
}
