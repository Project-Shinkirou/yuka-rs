// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import java.util.HashMap;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONObject;

/** LoveDere's cg_main/page_*/
final class LovedereExtrasMenu implements ExtrasMenu {
    private final Listener listener;
    private final JSONArray pages;
    private final Map<String, Bitmap> artwork = new HashMap<>();
    private final Map<String, Bitmap> thumbnails = new HashMap<>();
    private final Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
    private int character;
    private int hair;
    private int costume;
    private int track = 9;
    private boolean musicPlaying = true;
    private boolean musicSelected;
    private JSONObject currentImage;
    private int frame;
    private int currentStyle;
    private Bitmap picture;

    private LovedereExtrasMenu(JSONObject catalogue, Listener listener) {
        pages = catalogue.optJSONArray("pages");
        if (pages == null || pages.length() != 5 || catalogue.optInt("music_tracks") != 20)
            throw new IllegalArgumentException("Invalid LoveDere extras catalogue");
        this.listener = listener;
    }

    static LovedereExtrasMenu load(long session, JSONObject catalogue, Listener listener) {
        LovedereExtrasMenu result = new LovedereExtrasMenu(catalogue, listener);
        try {
            for (int page = 1; page <= 5; page++) result.loadArt(session, "cgmode_bace0" + page, 0);
            result.loadArt(session, "cgmode_bt01", 40);
            result.loadArt(session, "cgmode_bt02", 10);
            result.loadArt(session, "cgmode_bt03", 10);
            result.loadArt(session, "cgbgm_bt01", 40);
            result.loadArt(session, "cgbgm_bt02", 8);
            result.loadArt(session, "cgbgm_mdr", 0);
            result.loadArt(session, "cgbgm_title", 20);
            for (int page = 0; page < 5; page++) {
                JSONObject entries = result.pages.optJSONObject(page);
                for (String kind : new String[]{"images", "scenes"}) {
                    JSONArray items = entries.optJSONArray(kind);
                    for (int index = 0; index < items.length(); index++) {
                        JSONObject entry = items.optJSONObject(index);
                        int id = entry.optInt("id") + (kind.equals("scenes") ? 19 : 0);
                        for (int hover = 0; hover < 2; hover++) result.thumbnails.put(page + ":" + id + ":" + hover,
                            OriginalAssets.decode(NativeBridge.extrasImage(session, page, id, hover == 0 ? -1 : -2)));
                    }
                }
            }
            return result;
        } catch (RuntimeException | Error failure) { result.release(); throw failure; }
    }

    private void loadArt(long session, String name, int count) {
        for (int sequence = count == 0 ? -1 : 0; sequence < count; sequence++) {
            Bitmap image = OriginalAssets.decode(NativeBridge.image(session, "ykg\\extra\\" + name + ".ykg", sequence));
            if (image == null) throw new IllegalArgumentException("Missing LoveDere extras artwork: " + name);
            artwork.put(name + ":" + sequence, image);
        }
    }
    private void image(Canvas canvas, String name, int sequence, int x, int y) {
        canvas.drawBitmap(artwork.get(name + ":" + sequence), x, y, paint);
    }

    @Override public void draw(Canvas canvas, float px, float py) {
        if (currentImage != null) {
            canvas.drawColor(Color.BLACK);
            if (picture != null) canvas.drawBitmap(picture, null, new RectF(0, 0, 800, 600), paint);
            return;
        }
        image(canvas, "cgmode_bace0" + (character + 1), -1, 0, 0);
        image(canvas, "cgbgm_mdr", -1, 25, 451);
        for (int page = 0; page < 5; page++) {
            if (page == character) continue;
            int sequence = character * 8 + (page < character ? page : page - 1) * 2;
            boolean hover = LovedereMenus.hit(px, py, 11 + page * 121, 13, 121, 51);
            image(canvas, "cgmode_bt01", sequence + (hover ? 0 : 1), 11 + page * 121, 13);
        }
        image(canvas, "cgmode_bt02", character * 2 + (LovedereMenus.hit(px, py, 657, 550, 143, 50) ? 1 : 0), 657, 550);
        if (character != 4) {
            for (int option = 0; option < 3; option++) image(canvas, "cgmode_bt03", option * 2 + (hair == option ? 1 : 0), 633, 16 + option * 24);
            if (character != 0) {
                image(canvas, "cgmode_bt03", costume == 0 ? 9 : 8, 633, 88);
                image(canvas, "cgmode_bt03", costume == 1 ? 7 : 6, 633, 112);
            }
        }
        JSONObject page = pages.optJSONObject(character);
        for (String kind : new String[]{"images", "scenes"}) {
            JSONArray entries = page.optJSONArray(kind);
            for (int index = 0; index < entries.length(); index++) {
                JSONObject entry = entries.optJSONObject(index);
                int id = entry.optInt("id") + (kind.equals("scenes") ? 19 : 0);
                int x = entry.optInt("x"), y = entry.optInt("y");
                boolean hover = entry.optBoolean("unlocked") && LovedereMenus.hit(px, py, x, y, 100, 75);
                Bitmap thumbnail = thumbnails.get(character + ":" + id + ":" + (hover ? 1 : 0));
                if (thumbnail != null) canvas.drawBitmap(thumbnail, x, y, paint);
            }
        }
        if (musicSelected) image(canvas, "cgbgm_title", track - 1, 40, 460);
        for (int number = 0; number < 20; number++) image(canvas, "cgbgm_bt01", number + (musicSelected && number + 1 == track ? 20 : 0), 29 + number * 29, 502);
        for (int button = 0; button < 4; button++) image(canvas, "cgbgm_bt02",
            button + (LovedereMenus.hit(px, py, 385 + button * 57, 452, 52, 40) ? 4 : 0), 385 + button * 57, 452);
    }

    private int style() { return character == 4 ? 0 : hair + (character == 0 ? 0 : 3 * costume); }
    private int frameCount() {
        JSONArray variants = currentImage.optJSONArray("variants");
        return variants == null ? 0 : variants.optInt(currentStyle);
    }
    private void requestFrame() { listener.image(character, currentImage.optInt("id"), currentStyle * 10000 + frame); }
    private void setTrack(int value) {
        track = (value + 19) % 20 + 1;
        musicPlaying = true; musicSelected = true; listener.music(track);
    }

    @Override public void tap(float x, float y) {
        if (currentImage != null) {
            if (++frame >= frameCount()) back(); else requestFrame();
            return;
        }
        if (LovedereMenus.hit(x, y, 657, 550, 143, 50)) { listener.close(); return; }
        for (int page = 0; page < 5; page++) if (LovedereMenus.hit(x, y, 11 + page * 121, 13, 121, 51)) { character = page; return; }
        if (character != 4 && x >= 633 && x < 789 && y >= 16 && y < (character == 0 ? 84 : 132)) {
            int option = (int)((y - 16) / 24);
            if (option < 3) hair = option; else costume = option == 3 ? 0 : 1;
            return;
        }
        JSONObject page = pages.optJSONObject(character);
        for (String kind : new String[]{"images", "scenes"}) {
            JSONArray entries = page.optJSONArray(kind);
            for (int index = 0; index < entries.length(); index++) {
                JSONObject entry = entries.optJSONObject(index);
                if (!entry.optBoolean("unlocked") || !LovedereMenus.hit(x, y, entry.optInt("x"), entry.optInt("y"), 100, 75)) continue;
                if (kind.equals("scenes")) listener.replay(character, entry.optInt("id"), style());
                else {
                    currentStyle = style(); currentImage = entry; frame = 0;
                    if (frameCount() <= 0) { currentImage = null; return; }
                    requestFrame();
                }
                return;
            }
        }
        for (int number = 0; number < 20; number++)
            if (LovedereMenus.hit(x, y, 29 + number * 29, 502, 28, 37)) { setTrack(number + 1); return; }
        for (int button = 0; button < 4; button++) if (LovedereMenus.hit(x, y, 385 + button * 57, 452, 52, 40)) {
            if (button == 0) setTrack(track);
            else if (button == 1) { musicPlaying = false; listener.music(0); }
            else setTrack(track + (button == 2 ? -1 : 1));
            return;
        }
    }

    @Override public int soundSlot(float x, float y, boolean hover) {
        if (currentImage != null) return -1;
        if (LovedereMenus.hit(x, y, 657, 550, 143, 50)) return hover ? 102 : 100;
        for (int page = 0; page < 5; page++) if (page != character && LovedereMenus.hit(x, y, 11 + page * 121, 13, 121, 51)) return hover ? 102 : 100;
        JSONObject page = pages.optJSONObject(character);
        for (String kind : new String[]{"images", "scenes"}) {
            JSONArray entries = page.optJSONArray(kind);
            for (int i = 0; i < entries.length(); i++) {
                JSONObject entry = entries.optJSONObject(i);
                if (entry.optBoolean("unlocked") && LovedereMenus.hit(x, y, entry.optInt("x"), entry.optInt("y"), 100, 75)) return hover ? 102 : 100;
            }
        }
        return -1;
    }
    @Override public void back() {
        if (currentImage != null) {
            currentImage = null;
            if (picture != null) { picture.recycle(); picture = null; }
        } else listener.close();
    }
    @Override public int musicTrack() { return musicPlaying ? track : 0; }
    @Override public void showImage(Bitmap image, int page, int item, int variant) {
        if (currentImage != null && character == page && currentImage.optInt("id") == item
                && currentStyle * 10000 + frame == variant) {
            if (picture != null) picture.recycle();
            picture = image;
        } else if (image != null) image.recycle();
    }
    @Override public void release() {
        for (Bitmap image : artwork.values()) image.recycle(); artwork.clear();
        for (Bitmap image : thumbnails.values()) if (image != null) image.recycle(); thumbnails.clear();
        if (picture != null) picture.recycle(); picture = null;
    }
}
