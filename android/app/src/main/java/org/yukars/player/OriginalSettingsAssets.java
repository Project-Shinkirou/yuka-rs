// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.graphics.Bitmap;
import java.util.HashMap;
import java.util.Map;

/** Lazily loaded original option backgrounds and sprite sequences, shared by all eight pages. */
final class OriginalSettingsAssets {
    static final String[] BACKGROUNDS = {"op_base_screen", "op_base_text01", "op_base_text02", "op_base_sound",
        "op_base_voice01", "op_base_voice02", "op_base_voice03", "op_base_voice04"};
    private final Map<String, Bitmap> images = new HashMap<>();
    final boolean dousei;
    final boolean lovedere;

    private OriginalSettingsAssets(boolean dousei) { this(dousei, false); }
    private OriginalSettingsAssets(boolean dousei, boolean lovedere) { this.dousei = dousei; this.lovedere = lovedere; }

    static OriginalSettingsAssets loadLovedere(long session) {
        OriginalSettingsAssets result = new OriginalSettingsAssets(false, true);
        for (String name : new String[]{"option_gsbace", "option_txbace1", "option_txbace2", "option_sdbace",
                "option_bsbace1", "option_bsbace2", "option_bsbace3", "option_bsbace4"}) result.load(session, name, 0);
        result.load(session, "option_gsbt02", 34);
        result.load(session, "option_gsbt03", 4);
        result.load(session, "option_gsbt04", 16);
        result.load(session, "option_gsbt05", 2);
        for (int character = 1; character <= 4; character++)
            for (int variant = 1; variant <= 3; variant++)
                result.loadFrom(session, "ykg\\system\\commu\\", "option_cwbace" + character + "_" + variant, 0);
        result.loadFrom(session, "ykg\\system\\commu\\", "option_cwbt1", 40);
        result.loadFrom(session, "ykg\\system\\commu\\", "option_cwbt2", 10);
        return result;
    }

    static OriginalSettingsAssets load(long session) {
        return load(session, false);
    }

    static OriginalSettingsAssets load(long session, boolean dousei) {
        OriginalSettingsAssets result = new OriginalSettingsAssets(dousei);
        for (String name : BACKGROUNDS) result.load(session, name, 0);
        result.load(session, "op_btn01", 51);
        result.load(session, "op_page", 12);
        result.load(session, "op_var", 1);
        result.load(session, "op_sound_test", 6);
        return result;
    }

    private void load(long session, String name, int count) {
        loadFrom(session, "ykg\\system\\option\\", name, count);
    }

    private void loadFrom(long session, String directory, String name, int count) {
        String path = directory + name + ".ykg";
        if (count == 0) images.put(name + ":-1", OriginalAssets.decode(NativeBridge.image(session, path, -1)));
        for (int index = 0; index < count; index++)
            images.put(name + ":" + index, OriginalAssets.decode(NativeBridge.image(session, path, index)));
    }

    Bitmap bitmap(String name, int sequence) {
        Bitmap bitmap = images.get(name + ":" + sequence);
        if (bitmap == null) throw new IllegalArgumentException("Missing option image " + name + " sequence " + sequence);
        return bitmap;
    }
}
