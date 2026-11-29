// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.Handler;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.KeyEvent;
import android.view.View;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.EditText;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.UUID;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.json.JSONArray;
import org.json.JSONObject;

/** Dedicated LoveDere original-art/menu/voice/preferences tests; uses isolated test saves. */
public final class LovedereInstrumentation extends Instrumentation {
    private Bundle arguments;
    private long session;
    private String stage = "create";
    private final JSONObject activityWorkflows = new JSONObject();
    @Override public void onCreate(Bundle supplied) {
        super.onCreate(supplied); arguments = supplied == null ? new Bundle() : new Bundle(supplied); start();
    }
    @Override public void onStart() { new Thread(this::runTests, "LoveDere original UI tests").start(); }

    private void runTests() {
        Bundle result = new Bundle(); JSONObject report = new JSONObject(); File scratch = null;
        int code = Activity.RESULT_CANCELED;
        try {
            String game = arguments.getString("game", ""); require(!game.isEmpty(), "game argument is required");
            scratch = new File(getTargetContext().getCacheDir(), "lovedere-ui-" + UUID.randomUUID());
            File saves = new File(scratch, "Save"), audio = new File(scratch, "audio");
            GameImporter.mkdir(saves); GameImporter.mkdir(audio);
            report.put("scratch", scratch.getAbsolutePath());
            session = NativeBridge.create(game, saves.getAbsolutePath(), audio.getAbsolutePath());
            require(session != 0 && NativeBridge.isLovedere(session), "incorrect runtime profile");
            stage = "original_art_and_title";
            OriginalAssets common = OriginalAssets.loadLovedere(session);
            OriginalSettingsAssets artwork = OriginalSettingsAssets.loadLovedere(session);
            require(common.isLovedere() && !common.isDousei(), "incorrect UI profile");
            require(common.bitmap("ld_window", -1).getWidth() == 800 && common.bitmap("ld_window", -1).getHeight() == 184, "message-window artwork dimensions differ");
            require(common.bitmap("ld_winst", -1).getWidth() == 600, "selection artwork is missing");
            LovedereFrontend frontend = LovedereFrontend.load(session);
            Bitmap rendered = Bitmap.createBitmap(800, 600, Bitmap.Config.ARGB_8888);
            frontend.drawTitle(new Canvas(rendered), -1, -1, false);
            png(rendered, new File(scratch, "original-title.png")); rendered.recycle();
            require(LovedereFrontend.titleAction(400, 300, false) == LovedereFrontend.TitleAction.START, "start hit target differs");
            require(LovedereFrontend.titleAction(400, 410, false) == LovedereFrontend.TitleAction.SETTINGS, "option hit target differs");
            require(LovedereFrontend.titleAction(400, 465, false) == null, "locked extras became actionable");
            require(LovedereFrontend.titleAction(400, 465, true) == LovedereFrontend.TitleAction.EXTRAS, "unlocked extras cannot open");
            require(LovedereFrontend.nameAction(480, 380) == 0 && LovedereFrontend.nameAction(610, 380) == 1, "name confirmation differs");
            require(LovedereFrontend.toolbarAction(765, 490, false) == LovedereFrontend.ToolbarAction.SKIP
                && LovedereFrontend.toolbarAction(765, 520, false) == LovedereFrontend.ToolbarAction.AUTO
                && LovedereFrontend.toolbarAction(700, 22, true) == LovedereFrontend.ToolbarAction.QUICK_SAVE, "original message controls differ");
            frontend.release(); report.put("original_title_name_window_art", true);

            stage = "twelve_original_option_word_pages";
            for (int page = 0; page < 12; page++) {
                Recording listener = new Recording(); OriginalSettingsMenu menu = menu(common, artwork, page, listener);
                menu.updateCommu(new JSONObject("{\"flags\":{\"500\":1,\"700\":1,\"800\":1,\"600\":1,\"552\":1}}"));
                rendered = Bitmap.createBitmap(800, 600, Bitmap.Config.ARGB_8888); menu.draw(new Canvas(rendered), -1, -1);
                png(rendered, new File(scratch, "original-settings-" + page + ".png")); rendered.recycle();
                if (page < 8) {
                    menu.tap(700, 355); require(listener.action == OriginalSaveMenu.Action.SCREEN, "screen routing differs");
                    menu.tap(700, 387); require(listener.action == OriginalSaveMenu.Action.TEXT, "text routing differs");
                    menu.tap(700, 420); require(listener.action == OriginalSaveMenu.Action.SOUND, "sound routing differs");
                    menu.tap(700, 452); require(listener.action == OriginalSaveMenu.Action.VOICE, "voice routing differs");
                    listener.action = null; menu.tap(700, 154);
                    require(menu.confirming() && listener.action == null, "title confirmation was skipped");
                    menu.tap(550, 300); require(!menu.confirming() && listener.action == null, "cancel did not close confirmation");
                    menu.tap(700, 154); menu.tap(420, 300);
                    require(listener.action == OriginalSaveMenu.Action.TITLE, "confirmed title action was lost");
                } else {
                    for (int tab = 0; tab < 4; tab++) { menu.tap(80 + 150 * tab, 578); require(listener.page == tab + 8, "word-list tab differs"); }
                    listener.flag = -999; menu.tap(150, 120); require(listener.flag == -999, "word list must not edit acquired-story flags");
                    menu.tap(700, 578); require(listener.action == OriginalSaveMenu.Action.RETURN, "word-list close differs");
                }
            }
            report.put("all_eight_settings_and_four_word_pages", true);
            stage = "setting_controls_and_detents";
            Recording listener = new Recording(); OriginalSettingsMenu menu = menu(common, artwork, 0, listener);
            menu.tap(240, 110); changed(listener, -1, 0);
            menu.tap(420, 210); changed(listener, 10, 2);
            menu.tap(240, 310); changed(listener, 11, 1);
            menu.tap(420, 410); changed(listener, 15, 2);
            menu = menu(common, artwork, 1, listener);
            require(menu.begin(90, 110), "text detents did not capture pointer"); menu.drag(450, 110, 0); menu.end(); changed(listener, 4, 0);
            require(menu.begin(90, 408), "auto detents did not capture pointer"); menu.end(); changed(listener, 5, 7200);
            menu.tap(240, 210); changed(listener, 3, 1);
            menu.tap(240, 310); changed(listener, 13, 0);
            menu.tap(240, 510); changed(listener, 12, 0);
            menu.tap(400, 25); require(listener.page == 2, "second text page missing");
            menu = menu(common, artwork, 2, listener); menu.tap(240, 110); changed(listener, 2, 1);
            menu.tap(420, 210); changed(listener, 14, 2);
            int[][] volumeFlags = {{20, 21}, {32, 30, 31}, {22, 24, 25, 23}, {26, 27}, {28, 29}};
            int sampleCount = 0;
            for (int page = 3; page < 8; page++) {
                menu = menu(common, artwork, page, listener);
                for (int row = 0; row < volumeFlags[page - 3].length; row++) {
                    int y = 103 + row * 99;
                    require(menu.begin(90, y), "volume detents did not capture pointer"); menu.drag(450, y, 0); menu.end(); changed(listener, volumeFlags[page - 3][row], 1000);
                    int by = row == 0 ? 62 : row == 1 ? 160 : row == 2 ? 260 : 359;
                    menu.tap(480, by + 10); changed(listener, volumeFlags[page - 3][row], 0);
                    if (page >= 4) { menu.tap(380, by + 10); require(listener.sample == sampleCount++, "voice sample order differs from displayed characters"); }
                }
            }
            require(sampleCount == 11, "all original voice test buttons were not covered");
            report.put("all_radio_volume_detents_and_mutes", true).put("voice_sample_buttons", sampleCount);

            stage = "native_voice_samples_and_settings";
            for (int sample = 0; sample < sampleCount; sample++) {
                JSONObject value = new JSONObject(NativeBridge.settingsSample(session, sample)); JSONArray paths = value.getJSONArray("paths");
                require(paths.length() > 0, "empty voice sample");
                for (int index = 0; index < paths.length(); index++) require(new File(paths.getString(index)).isFile(), "sample cache not created");
            }
            NativeBridge.command(session, "settings", "{\"4\":30,\"5\":2400,\"20\":200,\"21\":300,\"32\":500}");
            NativeBridge.command(session, "settings", "{\"22\":400}");
            JSONObject saved = flags(); require(saved.getInt("20") == 200 && saved.getInt("21") == 300 && saved.getInt("22") == 400 && saved.getInt("24") == 500, "original volume flags not applied");
            byte[] system = Files.readAllBytes(new File(saves, "System.dat").toPath());
            require(ByteBuffer.wrap(system).order(ByteOrder.LITTLE_ENDIAN).getInt(0x10) == 0x68, "System.dat has the wrong engine layout");
            NativeBridge.destroy(session); session = NativeBridge.create(game, saves.getAbsolutePath(), audio.getAbsolutePath());
            require(flags().getInt("22") == 400 && flags().getInt("4") == 30, "native settings did not persist");
            NativeBridge.command(session, "settings_reset", "text");
            require(flags().getInt("4") == 24 && flags().getInt("5") == 3200 && flags().getInt("20") == 200, "scoped defaults changed unrelated flags");
            report.put("eleven_native_voice_samples", true).put("native_0x68_system_persistence", true);

            stage = "save_and_history_original_controls";
            checkSaveHistory(common, scratch); report.put("save_pages_and_history_controls", true);
            NativeBridge.destroy(session); session = 0;
            stage = "actual_activity_settings_touch";
            checkActivity(scratch); report.put("actual_activity_touch", true).put("actual_activity_workflows", activityWorkflows);
            String popupSave = arguments.getString("popupSave", "");
            if (!popupSave.isEmpty()) {
                stage = "actual_scripted_word_popup";
                checkPopupActivity(scratch, popupSave);
                report.put("actual_scripted_word_popup", true);
            }
            report.put("passed", true); code = Activity.RESULT_OK;
        } catch (Throwable error) {
            try { report.put("passed", false).put("stage", stage).put("error", error.toString()); } catch (Exception ignored) { }
            result.putString("failure", stage + ": " + error);
        } finally {
            if (session != 0) try { NativeBridge.destroy(session); } catch (Throwable ignored) { }
            result.putString("summary", report.toString());
            if (scratch != null) try { Files.write(new File(scratch, "result.json").toPath(), report.toString().getBytes(StandardCharsets.UTF_8)); }
            catch (IOException error) { result.putString("report_error", error.toString()); }
            finish(code, result);
        }
    }

    private JSONObject flags() throws Exception { return new JSONObject(NativeBridge.state(session)).getJSONObject("settings").getJSONObject("flags"); }

    private void checkPopupActivity(File scratch, String fixture) throws Exception {
        MainActivity activity = (MainActivity) startActivitySync(new Intent(Intent.ACTION_MAIN)
            .setClassName(getTargetContext(), "org.yukars.player.MainActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK));
        View view = (View)field(activity, "gameView");
        try {
            await(() -> Boolean.TRUE.equals(field(activity, "nativeReady")) && !Boolean.TRUE.equals(field(activity, "busy"))
                && activitySettingsReady(view), 60000, "popup Activity did not initialize");
            java.lang.reflect.Method load = MainActivity.class.getDeclaredMethod("load", File.class); load.setAccessible(true);
            runOnMainSync(() -> { try { load.invoke(activity, new File(fixture)); } catch (Exception error) { throw new IllegalStateException(error); } });
            await(() -> activityState(view).optJSONArray("text_overlays") != null
                && activityState(view).getJSONArray("text_overlays").length() == 1, 15000, "original sys_massage did not produce its text drawable");
            JSONObject state = activityState(view), overlay = state.getJSONArray("text_overlays").getJSONObject(0);
            require(overlay.getJSONArray("rect").toString().equals("[120,220,680,280]") && !overlay.getString("text").isEmpty(), "popup original text or rectangle differs");
            require(!state.optBoolean("can_save") && !state.optBoolean("submenu_enabled"), "popup did not disable original menu functions");
            screenshot(view, new File(scratch, "activity-original-word-popup.png"));
            sendKeyDownUpSync(KeyEvent.KEYCODE_BACK); waitForIdleSync();
            require(field(activity, "settingsMenu") == null && field(activity, "slotMenu") == null
                && activityState(view).getJSONArray("text_overlays").length() == 1, "Android Back escaped the popup's disabled menu functions");
            touch(view, 400, 200, 400, 200);
            await(() -> activityState(view).getJSONArray("text_overlays").length() == 0, 15000, "click did not complete the original popup script");
            require(activityState(view).optBoolean("submenu_enabled"), "popup did not restore the saved KeyWait functions");
        } finally { runOnMainSync(activity::finish); }
    }
    private OriginalSettingsMenu menu(OriginalAssets common, OriginalSettingsAssets artwork, int page, Recording listener) throws Exception {
        return new OriginalSettingsMenu(common, artwork, page, flags(), true, listener);
    }
    private void checkSaveHistory(OriginalAssets common, File scratch) throws Exception {
        final int[] selected = {-1, -1};
        OriginalSaveMenu.Listener listener = new OriginalSaveMenu.Listener() {
            public void page(int page) { selected[0] = page; } public void slot(int row) { selected[1] = row; }
            public void confirm() { } public void cancel() { } public void action(OriginalSaveMenu.Action action) { }
        };
        for (boolean saving : new boolean[]{false, true}) {
            OriginalSaveMenu menu = new OriginalSaveMenu(common, saving, 19, 5, listener);
            Bitmap image = Bitmap.createBitmap(800, 600, Bitmap.Config.ARGB_8888); menu.draw(new Canvas(image), -1, -1);
            png(image, new File(scratch, saving ? "original-save.png" : "original-load.png")); image.recycle();
            menu.tap(605, 520); require(selected[0] == 19, "20th save page missing");
            menu.tap(200, 475); require(selected[1] == 5, "fifth save row missing");
        }
        require(OriginalSaveMenu.file(scratch, 19, 5).getName().equals("savedata.195"), "native slot addressing changed");
        JSONArray history = new JSONArray();
        for (int index = 0; index < 30; index++) history.put(new JSONObject().put("id", index).put("speaker", "鳴河 千歳")
            .put("dialogue", "履歴の表示と音声の再生を確認します。").put("voices", new JSONArray().put("fixture")));
        final long[] voice = {-1}; final boolean[] closed = {false};
        OriginalHistoryMenu menu = new OriginalHistoryMenu(common, history, new OriginalHistoryMenu.Listener() {
            public void close() { closed[0] = true; } public void voice(long id) { voice[0] = id; }
        });
        require(menu.maximumScroll() > 0, "history is not scrollable"); menu.move(-Float.MAX_VALUE); menu.tap(42, 45);
        require(voice[0] == 0, "history voice icon is not actionable");
        Bitmap image = Bitmap.createBitmap(800, 600, Bitmap.Config.ARGB_8888); menu.draw(new Canvas(image), -1, -1);
        png(image, new File(scratch, "original-history.png")); image.recycle(); menu.tap(770, 30); require(closed[0], "history close target differs");
    }

    private void checkActivity(File scratch) throws Exception {
        MainActivity activity = (MainActivity) startActivitySync(new Intent(Intent.ACTION_MAIN)
            .setClassName(getTargetContext(), "org.yukars.player.MainActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK));
        View view = (View) field(activity, "gameView"); JSONObject original = null;
        try {
            await(() -> Boolean.TRUE.equals(field(activity, "nativeReady")) && !Boolean.TRUE.equals(field(activity, "busy"))
                && activitySettingsReady(view), 60000, "bundled activity startup failed");
            require(Boolean.TRUE.equals(field(activity, "lovedereMode")), "Activity opened another game's frontend");
            original = activityFlags(view); screenshot(view, new File(scratch, "activity-title.png"));
            touch(view, 400, 410, 400, 410); await(() -> field(activity, "settingsMenu") != null, 30000, "title options tap failed");
            touch(view, 700, 385, 700, 385); awaitPage(activity, 1);
            touch(view, 90, 103, 450, 103); await(() -> activityFlags(view).optInt("4") == 0, 5000, "text-speed touch did not persist");
            touch(view, 400, 25, 400, 25); awaitPage(activity, 2);
            touch(view, 240, 110, 240, 110); await(() -> activityFlags(view).optInt("2") == 1, 5000, "font touch did not apply");
            screenshot(view, new File(scratch, "activity-text.png"));
            touch(view, 700, 452, 700, 452); awaitPage(activity, 4);
            touch(view, 450, 103, 90, 103); await(() -> activityFlags(view).optInt("22") == 0 && activityFlags(view).optInt("31") == 0, 5000, "master voice touch did not affect all character groups");
            touch(view, 400, 25, 400, 25); awaitPage(activity, 5);
            touch(view, 90, 103, 450, 103); await(() -> activityFlags(view).optInt("22") == 1000 && activityFlags(view).optInt("24") == 0, 5000, "individual voice changed another group");
            screenshot(view, new File(scratch, "activity-voice.png"));
            touch(view, 700, 420, 700, 420); awaitPage(activity, 3);
            touch(view, 480, 170, 480, 170); await(() -> activityFlags(view).optInt("21") == 0, 5000, "sound mute touch failed");
            touch(view, 700, 518, 700, 518); await(() -> field(activity, "settingsMenu") == null, 5000, "settings return tap failed");
            checkGameWorkflows(activity, view, scratch);
        } finally {
            if (original != null) {
                JSONObject restore = original; CountDownLatch finished = new CountDownLatch(1);
                ((Handler)field(activity, "engine")).post(() -> {
                    try { NativeBridge.command(((Long)uncheckedField(activity, "session")).longValue(), "settings", restore.toString()); }
                    finally { finished.countDown(); }
                });
                require(finished.await(10, TimeUnit.SECONDS), "restoring original Activity settings timed out");
            }
            runOnMainSync(activity::finish);
        }
    }

    private void checkGameWorkflows(MainActivity activity, View view, File scratch) throws Exception {
        stage = "activity_title_tools_long_press";
        hold(view, 400, 410); closeAndroidTools();
        activityWorkflows.put("title_options_long_press_tools", true);

        // Use the actual original controls to make advancing deterministic and allow an unread-skip toggle.
        touch(view, 400, 410, 400, 410); await(() -> field(activity, "settingsMenu") != null, 15000, "options did not reopen");
        touch(view, 700, 385, 700, 385); awaitPage(activity, 1);
        touch(view, 240, 210, 240, 210); await(() -> activityFlags(view).optInt("3") == 1, 5000, "all-text skip setting did not apply");
        touch(view, 90, 400, 90, 400); await(() -> activityFlags(view).optInt("5") == 7200, 5000, "long auto delay did not apply");
        touch(view, 700, 452, 700, 452); awaitPage(activity, 4);
        touch(view, 90, 103, 450, 103); await(() -> activityFlags(view).optInt("22") == 1000 && activityFlags(view).optInt("31") == 1000, 5000, "voice master did not restore for history playback");
        touch(view, 700, 518, 700, 518); await(() -> field(activity, "settingsMenu") == null && ready(activity), 5000, "return to title failed");

        stage = "activity_start_name_first_nine_black_pages";
        touch(view, 400, 300, 400, 300);
        await(() -> Boolean.TRUE.equals(field(activity, "nameEntry")), 5000, "Start did not open original name screen");
        require(((EditText)field(activity, "familyField")).getVisibility() == View.VISIBLE
            && ((EditText)field(activity, "givenField")).getVisibility() == View.VISIBLE, "original name fields are hidden");
        screenshot(view, new File(scratch, "activity-name.png"));
        touch(view, 480, 380, 480, 380);
        await(() -> !Boolean.TRUE.equals(field(activity, "nameEntry")) && playingStable(activity, view), 30000, "name confirmation did not start story");
        require(activityState(view).optString("dialogue").trim().equals("可爱女孩的条件是什么呢。"), "opening display substitution changed");
        require(frameIsBlack(view), "PROLOGUE_A @0x27 must start with its scripted black background");
        screenshot(view, new File(scratch, "activity-scripted-black-opening.png"));
        for (int page = 0; page < 9; page++) {
            advanceTouch(activity, view);
            if (page < 8) require(frameIsBlack(view), "scripted black narration changed before background command");
        }
        require(!frameIsBlack(view), "background did not appear after nine opening pages");
        screenshot(view, new File(scratch, "activity-first-background.png"));
        activityWorkflows.put("start_name_and_scripted_black_pages", 9);

        stage = "activity_auto_and_skip_toggles";
        touch(view, 765, 520, 765, 520);
        await(() -> activityState(view).optString("playback").equals("auto"), 5000, "Auto control did not activate");
        screenshot(view, new File(scratch, "activity-auto-indicator.png"));
        touch(view, 765, 520, 765, 520);
        await(() -> activityState(view).optString("playback").equals("manual"), 5000, "Auto control did not return to manual");
        touch(view, 765, 490, 765, 490);
        await(() -> activityState(view).optString("playback").equals("skip_all"), 5000, "Skip control did not activate all-text skip");
        screenshot(view, new File(scratch, "activity-skip-indicator.png"));
        touch(view, 765, 490, 765, 490);
        await(() -> activityState(view).optString("playback").equals("manual") && playingStable(activity, view), 30000, "Skip control did not return to a stable manual page");
        activityWorkflows.put("auto_skip_touch_toggles", true);

        stage = "activity_top_menu_quicksave_quickload";
        File saves = (File)field(activity, "saveDirectory");
        File quick = new File(saves, "savedata.999");
        String quickDialogue = activityState(view).optString("dialogue");
        openTopMenu(activity, view); touch(view, 700, 22, 700, 22);
        await(() -> quick.isFile() && quick.length() > 64 && ready(activity) && !Boolean.TRUE.equals(field(activity, "lovedereTopMenu")), 15000, "top-menu quick save failed");
        advanceTouch(activity, view);
        require(!activityState(view).optString("dialogue").equals(quickDialogue), "story did not move away from quick save");
        openTopMenu(activity, view); touch(view, 700, 55, 700, 55);
        await(() -> playingStable(activity, view) && activityState(view).optString("dialogue").equals(quickDialogue), 30000, "top-menu quick load did not restore dialogue");
        activityWorkflows.put("top_menu_quicksave_quickload", true);

        stage = "activity_original_slot_002_save";
        String savedDialogue = activityState(view).optString("dialogue");
        int savedFrame = frameHash(view);
        touch(view, 765, 575, 765, 575); await(() -> field(activity, "settingsMenu") != null, 15000, "story Options did not open");
        touch(view, 700, 286, 700, 286);
        await(() -> slotsReady(activity, true), 15000, "sidebar Save did not open original slots");
        touch(view, 555, 80, 555, 80); await(() -> slotsReady(activity, true) && ((OriginalSaveMenu)field(activity, "slotMenu")).page == 0, 15000, "save page 01 did not open");
        touch(view, 200, 185, 200, 185);
        await(() -> ((OriginalSaveMenu)field(activity, "slotMenu")).confirmation == 1, 10000, "slot 002 did not open save confirmation");
        EditText remark = (EditText)field(activity, "remarkField");
        require(remark.getVisibility() == View.VISIBLE, "native comment input is hidden");
        runOnMainSync(() -> remark.setText("Android UI QA"));
        screenshot(view, new File(scratch, "activity-slot-002-save-confirmation.png"));
        touch(view, 340, 360, 340, 360);
        File slot = new File(saves, "savedata.002");
        await(() -> slot.isFile() && slot.length() > 64 && slotsReady(activity, true)
            && ((OriginalSaveMenu)field(activity, "slotMenu")).confirmation == -1
            && ((OriginalSaveMenu)field(activity, "slotMenu")).slots[1].caption.equals("Android UI QA"), 15000, "original slot save or comment did not complete");
        screenshot(view, new File(scratch, "activity-slot-002-written.png"));
        touch(view, 700, 518, 700, 518); await(() -> field(activity, "slotMenu") == null && playingStable(activity, view), 10000, "save menu return did not resume story");
        advanceTouch(activity, view);
        stage = "activity_original_slot_002_load";
        touch(view, 765, 575, 765, 575); await(() -> field(activity, "settingsMenu") != null, 15000, "story Options did not reopen");
        touch(view, 700, 320, 700, 320); await(() -> slotsReady(activity, false), 15000, "sidebar Load did not open original slots");
        touch(view, 555, 80, 555, 80); await(() -> slotsReady(activity, false) && ((OriginalSaveMenu)field(activity, "slotMenu")).page == 0, 15000, "load page 01 did not open");
        touch(view, 200, 185, 200, 185); await(() -> ((OriginalSaveMenu)field(activity, "slotMenu")).confirmation == 1, 10000, "slot 002 did not open load confirmation");
        screenshot(view, new File(scratch, "activity-slot-002-load-confirmation.png"));
        touch(view, 420, 300, 420, 300);
        await(() -> field(activity, "slotMenu") == null && playingStable(activity, view)
            && activityState(view).optString("dialogue").equals(savedDialogue), 30000, "slot 002 load did not restore its dialogue");
        require(frameHash(view) == savedFrame, "slot 002 load did not restore native scene pixels");
        activityWorkflows.put("slot_002_save_load_comment_and_scene", true).put("slot_002_bytes", slot.length());

        stage = "activity_communication_word_lists_read_only";
        JSONObject beforeCommu = activityState(view).getJSONObject("commu");
        openTopMenu(activity, view); touch(view, 700, 220, 700, 220); awaitPage(activity, 8);
        for (int page = 8; page < 12; page++) {
            touch(view, 80 + 150 * (page - 8), 578, 80 + 150 * (page - 8), 578); awaitPage(activity, page);
            touch(view, 150, 120, 150, 120);
        }
        require(activityState(view).getJSONObject("commu").toString().equals(beforeCommu.toString()), "word-list viewing changed acquired-story flags");
        screenshot(view, new File(scratch, "activity-commu-read-only.png"));
        touch(view, 700, 578, 700, 578); await(() -> field(activity, "settingsMenu") == null && playingStable(activity, view), 10000, "word list did not return to story");
        touch(view, 765, 575, 765, 575);
        await(() -> field(activity, "settingsMenu") != null, 15000, "Options did not reopen after word lists");
        require(((OriginalSettingsMenu)field(activity, "settingsMenu")).page < 8, "word-list page replaced the remembered Options page");
        touch(view, 700, 518, 700, 518);
        await(() -> field(activity, "settingsMenu") == null && playingStable(activity, view), 10000, "Options did not return after word-list regression");
        activityWorkflows.put("commu_read_only_navigation", true);

        stage = "activity_history_real_voice";
        for (int attempts = 0; attempts < 60 && !historyHasVoice(activity); attempts++) advanceTouch(activity, view);
        require(historyHasVoice(activity), "opening route did not reach a voiced history entry");
        touch(view, 765, 545, 765, 545);
        await(() -> field(activity, "historyMenu") != null, 15000, "original history button did not open history");
        OriginalHistoryMenu history = (OriginalHistoryMenu)field(activity, "historyMenu");
        List<?> entries = (List<?>)field(history, "entries"); Object voiced = null;
        for (int index = entries.size() - 1; index >= 0; index--) if (Boolean.TRUE.equals(field(entries.get(index), "voice"))) { voiced = entries.get(index); break; }
        require(voiced != null, "voiced history item disappeared");
        float entryY = ((Float)field(voiced, "y")).floatValue();
        float desired = Math.max(0, Math.min(history.maximumScroll(), entryY - 100));
        float barY = history.maximumScroll() == 0 ? 158 : 158 + desired / history.maximumScroll() * 328;
        touch(view, 770, barY, 770, barY);
        float iconY = 35 + entryY - history.scrollPosition() + 18;
        require(iconY >= 35 && iconY < 570, "voiced history item is outside original viewport");
        touch(view, 42, iconY, 42, iconY);
        await(() -> field(field(activity, "historyAudio"), "player") != null, 10000, "history voice click did not create its MediaPlayer");
        screenshot(view, new File(scratch, "activity-history-voice.png"));
        touch(view, 770, 30, 770, 30); await(() -> field(activity, "historyMenu") == null && playingStable(activity, view), 10000, "history close did not resume story");
        activityWorkflows.put("history_real_voice_touch", true);

        stage = "activity_story_tools_long_press";
        hold(view, 765, 575); closeAndroidTools();
        await(() -> field(activity, "settingsMenu") != null, 15000, "story tools did not preserve paused original menu");
        int page = ((OriginalSettingsMenu)field(activity, "settingsMenu")).page;
        touch(view, 700, page >= 8 ? 578 : 518, 700, page >= 8 ? 578 : 518);
        await(() -> field(activity, "settingsMenu") == null && playingStable(activity, view), 10000, "story tools did not return to game");
        activityWorkflows.put("story_options_long_press_tools", true);
    }

    private static boolean ready(MainActivity activity) throws Exception {
        return !Boolean.TRUE.equals(field(activity, "busy")) && !Boolean.TRUE.equals(field(activity, "actionPending"));
    }
    private static boolean playingStable(MainActivity activity, View view) throws Exception {
        JSONObject state = activityState(view);
        return ready(activity) && "PLAYING".equals(String.valueOf(field(activity, "mode")))
            && state.optBoolean("can_save") && state.optBoolean("text_complete") && !state.optBoolean("paused");
    }
    private static JSONObject activityState(View view) throws Exception {
        synchronized (field(view, "frameLock")) { return new JSONObject(field(view, "state").toString()); }
    }
    private static int[] framePixels(View view) throws Exception {
        int[] pixels = new int[800 * 600];
        synchronized (field(view, "frameLock")) { ((Bitmap)field(view, "bitmap")).getPixels(pixels, 0, 800, 0, 0, 800, 600); }
        return pixels;
    }
    private static boolean frameIsBlack(View view) throws Exception {
        for (int pixel : framePixels(view)) if (pixel != 0xff000000) return false;
        return true;
    }
    private static int frameHash(View view) throws Exception { return Arrays.hashCode(framePixels(view)); }
    private void advanceTouch(MainActivity activity, View view) throws Exception {
        await(() -> playingStable(activity, view), 30000, "story did not reach stable manual dialogue");
        String before = activityState(view).optString("dialogue"); touch(view, 400, 350, 400, 350);
        await(() -> playingStable(activity, view) && !activityState(view).optString("dialogue").equals(before), 30000, "story tap did not advance dialogue");
    }
    private void openTopMenu(MainActivity activity, View view) throws Exception {
        await(() -> ready(activity), 10000, "engine did not become ready for top menu");
        touch(view, 785, 15, 785, 15);
        await(() -> Boolean.TRUE.equals(field(activity, "lovedereTopMenu")), 5000, "original top menu did not open");
    }
    private static boolean slotsReady(MainActivity activity, boolean saving) throws Exception {
        OriginalSaveMenu menu = (OriginalSaveMenu)field(activity, "slotMenu");
        return ready(activity) && menu != null && menu.saving == saving && menu.slots != null;
    }
    private boolean historyHasVoice(MainActivity activity) throws Exception {
        final boolean[] result = {false}; final Throwable[] failure = {null}; CountDownLatch inspected = new CountDownLatch(1);
        ((Handler)field(activity, "engine")).post(() -> {
            try {
                JSONArray history = new JSONArray(NativeBridge.history(((Long)uncheckedField(activity, "session")).longValue()));
                for (int index = 0; index < history.length(); index++) {
                    JSONArray voices = history.getJSONObject(index).optJSONArray("voices");
                    if (voices != null && voices.length() > 0) { result[0] = true; break; }
                }
            } catch (Throwable error) { failure[0] = error; }
            finally { inspected.countDown(); }
        });
        require(inspected.await(10, TimeUnit.SECONDS), "history inspection on engine thread timed out");
        if (failure[0] != null) throw new IOException("could not inspect actual history", failure[0]);
        return result[0];
    }
    private void hold(View view, float x, float y) {
        waitForIdleSync(); SystemClock.sleep(100); final long now = SystemClock.uptimeMillis();
        dispatchTouch(view, MotionEvent.ACTION_DOWN, x, y, now); SystemClock.sleep(850);
        dispatchTouch(view, MotionEvent.ACTION_UP, x, y, now); waitForIdleSync();
    }
    private void dispatchTouch(View view, int action, float x, float y, long down) {
        runOnMainSync(() -> {
            float scale = Math.min(view.getWidth() / 800f, view.getHeight() / 600f);
            float left = (view.getWidth() - 800 * scale) / 2, top = (view.getHeight() - 600 * scale) / 2;
            MotionEvent event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, left + x * scale, top + y * scale, 0);
            try { view.dispatchTouchEvent(event); } finally { event.recycle(); }
        });
    }
    private void closeAndroidTools() throws Exception {
        await(() -> {
            AccessibilityNodeInfo root = getUiAutomation().getRootInActiveWindow();
            return root != null && !root.findAccessibilityNodeInfosByText("安卓工具").isEmpty();
        }, 10000, "long press did not show Android save/import/export tools");
        AccessibilityNodeInfo root = getUiAutomation().getRootInActiveWindow();
        boolean closed = false;
        for (AccessibilityNodeInfo node : root.findAccessibilityNodeInfosByText("返回"))
            if ("返回".contentEquals(node.getText()) && node.performAction(AccessibilityNodeInfo.ACTION_CLICK)) { closed = true; break; }
        require(closed, "Android tools Return button could not be clicked");
        waitForIdleSync();
    }
    private static Object field(Object owner, String name) throws Exception {
        Field field = owner.getClass().getDeclaredField(name); field.setAccessible(true); return field.get(owner);
    }
    private static Object uncheckedField(Object owner, String name) {
        try { return field(owner, name); } catch (Exception error) { throw new IllegalStateException(error); }
    }
    private static JSONObject activityFlags(View view) throws Exception {
        synchronized (field(view, "frameLock")) {
            return new JSONObject(field(view, "state").toString()).getJSONObject("settings").getJSONObject("flags");
        }
    }
    private static boolean activitySettingsReady(View view) throws Exception {
        synchronized (field(view, "frameLock")) {
            return new JSONObject(field(view, "state").toString()).optJSONObject("settings") != null;
        }
    }
    private void awaitPage(MainActivity activity, int page) throws Exception {
        await(() -> field(activity, "settingsMenu") != null && ((OriginalSettingsMenu)field(activity, "settingsMenu")).page == page, 15000, "Activity page " + page + " did not open");
    }
    private void touch(View view, float x, float y, float endX, float endY) {
        waitForIdleSync(); SystemClock.sleep(100);
        runOnMainSync(() -> {
            float scale = Math.min(view.getWidth() / 800f, view.getHeight() / 600f);
            float left = (view.getWidth() - 800 * scale) / 2, top = (view.getHeight() - 600 * scale) / 2;
            long now = SystemClock.uptimeMillis();
            for (int step = 0; step < 3; step++) {
                MotionEvent event = MotionEvent.obtain(now, now + step * 20, step == 0 ? MotionEvent.ACTION_DOWN : step == 1 ? MotionEvent.ACTION_MOVE : MotionEvent.ACTION_UP,
                    left + (step == 0 ? x : endX) * scale, top + (step == 0 ? y : endY) * scale, 0);
                try { view.dispatchTouchEvent(event); } finally { event.recycle(); }
            }
        });
    }
    private void screenshot(View view, File file) throws IOException {
        Bitmap image = Bitmap.createBitmap(800, 600, Bitmap.Config.ARGB_8888);
        runOnMainSync(() -> {
            float scale = Math.min(view.getWidth() / 800f, view.getHeight() / 600f); Canvas canvas = new Canvas(image);
            canvas.scale(1 / scale, 1 / scale); canvas.translate(-(view.getWidth() - 800 * scale) / 2, -(view.getHeight() - 600 * scale) / 2); view.draw(canvas);
        });
        try { png(image, file); } finally { image.recycle(); }
    }
    private static void png(Bitmap bitmap, File destination) throws IOException {
        try (FileOutputStream stream = new FileOutputStream(destination)) { require(bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream), "PNG encoding failed"); }
    }
    private interface Condition { boolean ready() throws Exception; }
    private static void await(Condition condition, long timeout, String message) throws Exception {
        long end = SystemClock.elapsedRealtime() + timeout;
        do { if (condition.ready()) return; Thread.sleep(25); } while (SystemClock.elapsedRealtime() < end);
        throw new IOException(message);
    }
    private static void require(boolean value, String message) throws IOException { if (!value) throw new IOException(message); }
    private static void changed(Recording listener, int flag, int value) throws IOException { require(listener.flag == flag && listener.value == value, "expected setting " + flag + "=" + value); }
    private static final class Recording implements OriginalSettingsMenu.Listener {
        int flag = -999, value = -999, page = -1, sample = -1;
        OriginalSaveMenu.Action action;
        public void change(int flag, int value) { this.flag = flag; this.value = value; }
        public void page(int page) { this.page = page; }
        public void action(OriginalSaveMenu.Action action) { this.action = action; }
        public void sample(int voiceId) { sample = voiceId; }
        public void defaults(int section) { }
    }
}
