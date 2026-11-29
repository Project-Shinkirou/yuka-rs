// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.graphics.Canvas;
import android.graphics.Paint;

/** Shared sidebar and confirmation geometry copied from LoveDere's m_*.yks files. */
final class LovedereMenus {
    static final int[] Y = {78, 111, 144, 177, 210, 276, 309, 342, 375, 408, 441, 507};
    static final OriginalSaveMenu.Action[] ACTIONS = {OriginalSaveMenu.Action.OPTIONS,
        OriginalSaveMenu.Action.PREVIOUS_CHOICE, OriginalSaveMenu.Action.TITLE, OriginalSaveMenu.Action.EXIT,
        OriginalSaveMenu.Action.COMMU, OriginalSaveMenu.Action.SAVE, OriginalSaveMenu.Action.LOAD,
        OriginalSaveMenu.Action.SCREEN, OriginalSaveMenu.Action.TEXT, OriginalSaveMenu.Action.SOUND,
        OriginalSaveMenu.Action.VOICE, OriginalSaveMenu.Action.RETURN};
    private LovedereMenus() { }

    static void sidebar(Canvas canvas, OriginalAssets assets, Paint paint, OriginalSaveMenu.Action selected,
                        boolean canSave, float px, float py) {
        for (int index = 0; index < Y.length; index++) {
            boolean locked = !canSave && (index == 1 || index == 4 || index == 5);
            int sequence = index == 0 || ACTIONS[index] == selected ? index + 16
                : !locked && hit(px, py, 639, Y[index], 151, 22) ? index + 16 : index + 2;
            paint.setAlpha(locked ? 110 : 255);
            canvas.drawBitmap(assets.bitmap("option_gsbt01", sequence), 639, Y[index], paint);
        }
        paint.setAlpha(255);
    }

    static OriginalSaveMenu.Action action(float x, float y, boolean canSave) {
        for (int index = 1; index < Y.length; index++)
            if ((canSave || (index != 1 && index != 4 && index != 5)) && hit(x, y, 639, Y[index], 151, 22))
                return ACTIONS[index];
        return null;
    }

    static String prompt(OriginalSaveMenu.Action action) {
        return action == OriginalSaveMenu.Action.PREVIOUS_CHOICE ? "ld_ynsentaku"
            : action == OriginalSaveMenu.Action.TITLE ? "ld_yntitle" : "ld_ynend";
    }

    static void confirmation(Canvas canvas, OriginalAssets assets, Paint paint, String prompt,
                             boolean saving, float px, float py) {
        canvas.drawBitmap(assets.bitmap(prompt, -1), 0, 0, paint);
        int x = saving ? 285 : 363, y = saving ? 345 : 288;
        for (int button = 0; button < 2; button++)
            if (hit(px, py, x + 132 * button, y, 122, 38))
                canvas.drawBitmap(assets.bitmap("ld_ynbtn", button + (prompt.equals("ld_ynload") ? 2 : 0)), x + 132 * button, y, paint);
    }

    static int confirmationAction(float x, float y, boolean saving) {
        int left = saving ? 285 : 363, top = saving ? 345 : 288;
        for (int index = 0; index < 2; index++) if (hit(x, y, left + index * 132, top, 122, 38)) return index;
        return -1;
    }

    static boolean destructive(OriginalSaveMenu.Action action) {
        return action == OriginalSaveMenu.Action.PREVIOUS_CHOICE || action == OriginalSaveMenu.Action.TITLE
            || action == OriginalSaveMenu.Action.EXIT;
    }

    static boolean hit(float x, float y, float left, float top, float width, float height) {
        return LovedereFrontend.inside(x, y, left, top, width, height);
    }
}
