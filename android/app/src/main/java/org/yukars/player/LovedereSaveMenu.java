// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;

/** Original LoveDere save/load pages; slot addressing is supplied by the existing original-format codec. */
final class LovedereSaveMenu {
    private final OriginalSaveMenu menu;
    private final OriginalAssets assets;
    private final OriginalSaveMenu.Listener listener;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final Paint text = new Paint(Paint.ANTI_ALIAS_FLAG);

    LovedereSaveMenu(OriginalSaveMenu menu, OriginalAssets assets, OriginalSaveMenu.Listener listener) {
        this.menu = menu; this.assets = assets; this.listener = listener;
        text.setColor(0xffffffff); text.setTextSize(14);
    }

    void draw(Canvas canvas, float px, float py) {
        image(canvas, menu.saving ? "option_svbace" : "option_ldbace", -1, 0, 0);
        LovedereMenus.sidebar(canvas, assets, paint, menu.saving ? OriginalSaveMenu.Action.SAVE : OriginalSaveMenu.Action.LOAD,
            true, px, py);
        for (int index = 0; index < 5; index++) {
            int y = 60 + index * 98;
            boolean hover = LovedereMenus.hit(px, py, 26, y, 502, 89);
            image(canvas, "option_slbt01", (menu.saving ? 0 : 2) + (hover ? 1 : 0), 26, y);
            OriginalSaveMenu.Slot slot = menu.slots == null ? null : menu.slots[index];
            if (slot != null && slot.exists) {
                if (slot.thumbnail != null) canvas.drawBitmap(slot.thumbnail, null, new RectF(33, y + 7, 133, y + 82), paint);
                label(canvas, slot.error.isEmpty() ? slot.chapter : "SAVE ERROR", 193, y + 20, 195);
                label(canvas, slot.date, 393, y + 20, 135);
                label(canvas, slot.error.isEmpty() ? slot.caption : slot.error, 193, y + 56, 335);
            }
        }
        if (menu.page == 0) image(canvas, "option_slbt02", menu.saving ? 0 : 1, 33, 67);
        for (int index = 0; index < 20; index++) {
            int x = index < 10 ? 537 : 586, y = 60 + 49 * (index % 10);
            int state = index == menu.page ? 40 : LovedereMenus.hit(px, py, x, y, 40, 40) ? 20 : 0;
            image(canvas, "option_slbt03", index + state, x, y);
        }
        if (menu.confirming()) {
            String prompt = menu.navigation != null ? LovedereMenus.prompt(menu.navigation) : !menu.saving ? "ld_ynload"
                : menu.slots[menu.confirmation].exists ? "ld_ynuwagaki" : "ld_ynsave";
            LovedereMenus.confirmation(canvas, assets, paint, prompt, menu.navigation == null && menu.saving, px, py);
        }
    }

    void tap(float x, float y) {
        if (menu.confirming()) {
            int selected = LovedereMenus.confirmationAction(x, y, menu.navigation == null && menu.saving);
            if (selected == 0) listener.confirm();
            else if (selected == 1) listener.cancel();
            return;
        }
        for (int index = 0; index < 5; index++)
            if (LovedereMenus.hit(x, y, 26, 60 + 98 * index, 502, 89)) { listener.slot(index + 1); return; }
        for (int index = 0; index < 20; index++)
            if (LovedereMenus.hit(x, y, index < 10 ? 537 : 586, 60 + 49 * (index % 10), 40, 40)) {
                listener.page(index); return;
            }
        OriginalSaveMenu.Action action = LovedereMenus.action(x, y, true);
        if (action != null) listener.action(action);
    }

    int soundSlot(float x, float y, boolean hover) {
        if (menu.confirming()) return LovedereMenus.confirmationAction(x, y, menu.navigation == null && menu.saving) >= 0
            ? (hover ? 102 : 100) : -1;
        if (LovedereMenus.action(x, y, true) != null) return hover ? 102 : 100;
        for (int index = 0; index < 5; index++)
            if (LovedereMenus.hit(x, y, 26, 60 + 98 * index, 502, 89)) return hover ? 102 : 100;
        for (int index = 0; index < 20; index++)
            if (index != menu.page && LovedereMenus.hit(x, y, index < 10 ? 537 : 586, 60 + 49 * (index % 10), 40, 40))
                return hover ? -1 : 100;
        return -1;
    }

    private void image(Canvas canvas, String name, int sequence, float x, float y) {
        canvas.drawBitmap(assets.bitmap(name, sequence), x, y, paint);
    }

    private void label(Canvas canvas, String value, float x, float y, float width) {
        canvas.save(); canvas.clipRect(x, y, x + width, y + 24);
        canvas.drawText(value.replace('\n', ' ').replace('\r', ' '), x, y - text.ascent(), text); canvas.restore();
    }
}
