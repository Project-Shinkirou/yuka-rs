// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.graphics.Canvas;
import android.graphics.Paint;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** LoveDere m_screen/text/sound/voice controls. Values are its original GlobalFlag IDs and ten detents. */
final class LovedereSettingsMenu {
    private static final String[] BACKGROUNDS = {"option_gsbace", "option_txbace1", "option_txbace2", "option_sdbace",
        "option_bsbace1", "option_bsbace2", "option_bsbace3", "option_bsbace4"};
    private static final int[][] VOICE_FLAGS = {{32, 30, 31}, {22, 24, 25, 23}, {26, 27}, {28, 29}};
    private static final int[][] VOICE_SAMPLES = {{0, 1, 2}, {3, 4, 5, 6}, {7, 8}, {9, 10}};
    private static final int[] VOLUMES = {0, 200, 300, 400, 500, 600, 700, 800, 900, 1000};
    private final OriginalAssets common;
    private final OriginalSettingsAssets artwork;
    private final OriginalSettingsMenu.Listener listener;
    private final int page;
    private final boolean canSave;
    private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
    private final List<Radio> radios = new ArrayList<>();
    private final List<Slider> sliders = new ArrayList<>();
    private JSONObject flags;
    private Slider dragging;
    private OriginalSaveMenu.Action navigation;
    private final LovedereCommuMenu commu;

    private static final class Radio {
        final int flag, value, sequence, x, y;
        Radio(int flag, int value, int sequence, int x, int y) {
            this.flag = flag; this.value = value; this.sequence = sequence; this.x = x; this.y = y;
        }
    }
    private static final class Slider {
        final int flag, y;
        Slider(int flag, int y) { this.flag = flag; this.y = y; }
    }

    LovedereSettingsMenu(OriginalAssets common, OriginalSettingsAssets artwork, int page, JSONObject flags,
                         boolean canSave, OriginalSettingsMenu.Listener listener) {
        this.common = common; this.artwork = artwork; this.page = page; this.flags = flags;
        this.canSave = canSave; this.listener = listener;
        commu = page >= 8 ? new LovedereCommuMenu(artwork, page - 8, listener) : null;
        if (commu != null) return;
        if (page == 0) {
            radio(-1, new int[]{1, 0}, new int[]{0, 1}, 99);
            radio(10, new int[]{0, 1, 2}, new int[]{2, 3, 12}, 198);
            radio(11, new int[]{0, 1}, new int[]{4, 5}, 297);
            radio(15, new int[]{0, 1, 2}, new int[]{6, 7, 8}, 396);
        } else if (page == 1) {
            sliders.add(new Slider(4, 103)); sliders.add(new Slider(5, 400));
            radio(3, new int[]{0, 1}, new int[]{9, 10}, 198);
            radio(13, new int[]{1, 0}, new int[]{11, 12}, 297);
            radio(12, new int[]{1, 0}, new int[]{11, 12}, 495);
        } else if (page == 2) {
            radio(2, new int[]{0, 1}, new int[]{13, 14}, 99);
            radio(14, new int[]{0, 1, 2}, new int[]{12, 15, 16}, 198);
        } else if (page == 3) {
            sliders.add(new Slider(20, 103)); sliders.add(new Slider(21, 202));
        } else {
            int[] ids = VOICE_FLAGS[page - 4];
            for (int row = 0; row < ids.length; row++) sliders.add(new Slider(ids[row], 103 + row * 99));
        }
    }

    private void radio(int flag, int[] values, int[] sequences, int y) {
        for (int i = 0; i < values.length; i++) radios.add(new Radio(flag, values[i], sequences[i], 30 + 169 * i, y));
    }
    void update(JSONObject updated) { if (dragging == null) flags = updated; }
    void updateCommu(JSONObject state) { if (commu != null) commu.update(state); }
    int value(int flag) {
        int fallback = flag == 4 ? 24 : flag == 5 ? 3200 : flag == 20 || flag == 21 ? 700
            : flag >= 22 && flag <= 32 ? 1000 : flag == -1 || flag == 10 || flag == 14 || flag == 15 || flag == 16 ? 1 : 0;
        return flags.optInt(Integer.toString(flag), fallback);
    }
    boolean confirming() { return navigation != null; }
    void cancelConfirmation() { navigation = null; }

    void draw(Canvas canvas, float px, float py) {
        if (commu != null) { commu.draw(canvas, px, py); return; }
        image(canvas, BACKGROUNDS[page], -1, 0, 0);
        OriginalSaveMenu.Action selected = page == 0 ? OriginalSaveMenu.Action.SCREEN : page <= 2 ? OriginalSaveMenu.Action.TEXT
            : page == 3 ? OriginalSaveMenu.Action.SOUND : OriginalSaveMenu.Action.VOICE;
        LovedereMenus.sidebar(canvas, common, paint, selected, canSave, px, py);
        if (page == 1 || page == 2) {
            for (int i = 0; i < 2; i++) image(canvas, "option_gsbt04", i + (page == i + 1 ? 8 : 0), 248 + 110 * i, 12);
        } else if (page >= 4) {
            for (int i = 0; i < 4; i++) image(canvas, "option_gsbt04", 4 + i + (page == i + 4 ? 8 : 0), 248 + 110 * i, 12);
        }
        for (Radio radio : radios)
            image(canvas, "option_gsbt02", radio.sequence + (value(radio.flag) == radio.value ? 17 : 0), radio.x, radio.y);
        for (int row = 0; row < sliders.size(); row++) {
            Slider slider = sliders.get(row);
            int selectedDetent = detent(slider.flag, value(slider.flag));
            int hoverDetent = LovedereMenus.hit(px, py, 80, slider.y, 389, 17) ? detentAt(px) : -1;
            for (int i = 0; i < 10; i++)
                if (i == selectedDetent || i == hoverDetent) image(canvas, "option_gsbt05", i == selectedDetent ? 0 : 1, 90 + 39 * i, slider.y);
            if (page >= 3) {
                int y = buttonY(row);
                if (page >= 4) image(canvas, "option_gsbt03", LovedereMenus.hit(px, py, 347, y, 90, 22) ? 2 : 0, 347, y);
                image(canvas, "option_gsbt03", LovedereMenus.hit(px, py, 447, y, 90, 22) ? 3 : 1, 447, y);
            }
        }
        if (confirming()) LovedereMenus.confirmation(canvas, common, paint, LovedereMenus.prompt(navigation), false, px, py);
    }

    private static int buttonY(int row) { return row == 0 ? 62 : row == 1 ? 160 : row == 2 ? 260 : 359; }
    private static int detentAt(float x) { return Math.max(0, Math.min(9, Math.round((x - 99) / 39))); }
    private static int detent(int flag, int value) {
        if (flag == 4) return Math.max(0, Math.min(9, (54 - value + 3) / 6));
        if (flag == 5) return Math.max(0, Math.min(9, (7200 - value + 400) / 800));
        int closest = 0;
        for (int i = 1; i < VOLUMES.length; i++) if (Math.abs(VOLUMES[i] - value) < Math.abs(VOLUMES[closest] - value)) closest = i;
        return closest;
    }
    private void change(int flag, int value) {
        try {
            flags.put(Integer.toString(flag), value);
            if (flag == 32) for (int voice = 22; voice <= 31; voice++) flags.put(Integer.toString(voice), value);
            if (flag == 30) for (int voice = 28; voice <= 29; voice++) flags.put(Integer.toString(voice), value);
            if (flag == 31) for (int voice = 22; voice <= 27; voice++) flags.put(Integer.toString(voice), value);
        } catch (JSONException error) { throw new IllegalStateException(error); }
        listener.change(flag, value);
    }
    private void setSlider(Slider slider, float x) {
        int detent = detentAt(x);
        int next = slider.flag == 4 ? 54 - detent * 6 : slider.flag == 5 ? 7200 - detent * 800 : VOLUMES[detent];
        if (value(slider.flag) != next) change(slider.flag, next);
    }
    boolean begin(float x, float y) {
        if (commu != null) return false;
        if (confirming()) return false;
        for (Slider slider : sliders) if (LovedereMenus.hit(x, y, 80, slider.y - 8, 389, 33)) {
            dragging = slider; setSlider(slider, x); return true;
        }
        return false;
    }
    void drag(float x, float y) { if (dragging != null) setSlider(dragging, x); }
    void end() { dragging = null; }
    int soundSlot(float x, float y, boolean hover) {
        if (commu != null) return commu.soundSlot(x, y, hover);
        if (confirming()) return LovedereMenus.confirmationAction(x, y, false) >= 0 ? (hover ? 102 : 100) : -1;
        if (LovedereMenus.action(x, y, canSave) != null) return hover ? 102 : 100;
        for (Radio radio : radios) if (value(radio.flag) != radio.value && LovedereMenus.hit(x, y, radio.x, radio.y, 150, 25)) return hover ? -1 : 100;
        if ((page == 1 || page == 2 || page >= 4) && LovedereMenus.hit(x, y, 248, 12, page < 3 ? 210 : 430, 33)) return hover ? -1 : 100;
        if (page >= 3) for (int row = 0; row < sliders.size(); row++)
            if (LovedereMenus.hit(x, y, page >= 4 ? 347 : 447, buttonY(row), page >= 4 ? 190 : 90, 22)) return hover ? -1 : 100;
        return -1;
    }
    void tap(float x, float y) {
        if (commu != null) { commu.tap(x, y); return; }
        if (confirming()) {
            int selected = LovedereMenus.confirmationAction(x, y, false);
            if (selected == 0) { OriginalSaveMenu.Action action = navigation; navigation = null; listener.action(action); }
            else if (selected == 1) navigation = null;
            return;
        }
        OriginalSaveMenu.Action action = LovedereMenus.action(x, y, canSave);
        if (action != null) {
            if (LovedereMenus.destructive(action)) navigation = action; else listener.action(action);
            return;
        }
        if ((page == 1 || page == 2) && y >= 12 && y < 45) {
            for (int i = 0; i < 2; i++) if (x >= 248 + 110 * i && x < 348 + 110 * i) { listener.page(i + 1); return; }
        }
        if (page >= 4 && y >= 12 && y < 45) {
            for (int i = 0; i < 4; i++) if (x >= 248 + 110 * i && x < 348 + 110 * i) { listener.page(i + 4); return; }
        }
        for (Radio radio : radios) if (LovedereMenus.hit(x, y, radio.x, radio.y, 150, 25)) { change(radio.flag, radio.value); return; }
        for (Slider slider : sliders) if (LovedereMenus.hit(x, y, 80, slider.y - 8, 389, 33)) { setSlider(slider, x); return; }
        if (page >= 3) for (int row = 0; row < sliders.size(); row++) {
            if (LovedereMenus.hit(x, y, 447, buttonY(row), 90, 22)) { change(sliders.get(row).flag, 0); return; }
            if (page >= 4 && LovedereMenus.hit(x, y, 347, buttonY(row), 90, 22)) { listener.sample(VOICE_SAMPLES[page - 4][row]); return; }
        }
    }
    private void image(Canvas canvas, String name, int sequence, float x, float y) {
        canvas.drawBitmap(artwork.bitmap(name, sequence), x, y, paint);
    }
}
