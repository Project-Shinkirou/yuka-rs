// SPDX-License-Identifier: GPL-3.0-only
package org.yukars.player;

import android.content.res.AssetFileDescriptor;
import android.content.res.AssetManager;
import android.system.ErrnoException;
import android.system.Os;
import android.system.StructStat;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Small mount descriptions for independently compressed containers stored in the installed APK. */
final class ApkResources {
    static final String MANIFEST = ".apk-resources.json";
    private static final int MAX_MANIFEST_BYTES = 65536;

    interface Locator { Range locate(String asset) throws IOException; }

    static final class Range {
        final long offset;
        final long length;
        Range(long offset, long length) { this.offset = offset; this.length = length; }
    }

    private ApkResources() {}

    static File prepare(AssetManager assets, File apk, BundledGame.Bundle bundle,
                        File privateDirectory, GameImporter.Progress progress) throws IOException {
        File source = apk.getCanonicalFile();
        try (FileInputStream installed = new FileInputStream(source)) {
            StructStat expected = stat(installed);
            return prepare(asset -> {
                try (AssetFileDescriptor descriptor = assets.openFd(asset)) {
                    StructStat backing;
                    try { backing = Os.fstat(descriptor.getFileDescriptor()); }
                    catch (ErrnoException error) { throw new IOException("无法检查安装包资源文件", error); }
                    if (expected.st_dev != backing.st_dev || expected.st_ino != backing.st_ino)
                        throw new IOException("游戏资源不在当前完整安装包中，请使用完整 APK");
                    return new Range(descriptor.getStartOffset(), descriptor.getLength());
                }
            }, source, bundle, privateDirectory, progress);
        }
    }

    private static StructStat stat(FileInputStream input) throws IOException {
        try { return Os.fstat(input.getFD()); }
        catch (ErrnoException error) { throw new IOException("无法检查当前安装包", error); }
    }

    /** Locator is injectable so migration failure and mount refresh can be checked without large assets. */
    static synchronized File prepare(Locator assets, File apk, BundledGame.Bundle bundle,
                                     File privateDirectory, GameImporter.Progress progress) throws IOException {
        if (!bundle.directApk || bundle.requiresPreparedResources)
            throw new IOException("资源清单不是完整的 APK 按需资源包");
        File source = apk.getCanonicalFile();
        if (!source.isFile()) throw new IOException("当前安装包不存在");
        File directory = new File(privateDirectory, "game-bundled-" + bundle.id);
        List<Range> ranges = new ArrayList<>();
        JSONArray files = new JSONArray();
        try {
            for (BundledGame.Resource resource : bundle.files) {
                checkCancelled(progress);
                Range range = assets.locate(resource.asset);
                validateRange(range, resource.encodedSize, source.length(), ranges, resource.name);
                checkCancelled(progress);
                Range metadata = assets.locate(resource.metadataAsset);
                validateRange(metadata, resource.metadataSize, source.length(), ranges, resource.name + " index");
                files.put(new JSONObject().put("name", resource.name).put("offset", range.offset)
                    .put("length", range.length).put("size", resource.size).put("sha256", resource.sha256)
                    .put("metadataOffset", metadata.offset).put("metadataLength", metadata.length)
                    .put("metadataSha256", resource.metadataSha256));
            }
            checkCancelled(progress);
            JSONObject mapping = new JSONObject().put("version", 1).put("apk", source.getAbsolutePath()).put("files", files);
            if (bundle.displayText != null) mapping.put("displayText", bundle.displayText);
            byte[] bytes = mapping.toString().getBytes(StandardCharsets.UTF_8);
            if (bytes.length > MAX_MANIFEST_BYTES) throw new IOException("APK 资源映射过大");
            GameImporter.mkdir(directory);
            File destination = new File(directory, MANIFEST);
            File partial = new File(directory, MANIFEST + ".part");
            try {
                try (FileOutputStream output = new FileOutputStream(partial)) {
                    output.write(bytes);
                    output.getFD().sync();
                }
                checkCancelled(progress);
                Files.move(partial.toPath(), destination.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } finally { Files.deleteIfExists(partial.toPath()); }
            progress.update(bundle.name + " · 已连接 APK 内资源，无需完整解压");
            return directory;
        } catch (JSONException error) { throw new IOException("无法记录 APK 资源映射", error); }
    }

    private static void validateRange(Range range, long expected, long fileSize, List<Range> ranges, String name) throws IOException {
        if (range == null || range.offset < 0 || range.length != expected || range.length <= 0
                || range.length > fileSize || range.offset > fileSize - range.length)
            throw new IOException("安装包资源范围无效：" + name);
        for (Range previous : ranges)
            if (range.offset < previous.offset + previous.length && previous.offset < range.offset + range.length)
                throw new IOException("安装包资源范围重叠：" + name);
        ranges.add(range);
    }

    /** Native initialization validates the new backend before the Activity calls this operation. */
    static synchronized long finishMigration(BundledGame.Bundle bundle, File directory) throws IOException {
        if (!bundle.directApk || !directory.getName().equals("game-bundled-" + bundle.id))
            throw new IOException("拒绝清理不匹配的游戏目录");
        verifyMapping(bundle, new File(directory, MANIFEST));
        long removed = 0;
        for (BundledGame.Resource resource : bundle.files) {
            removed += removeRegular(new File(directory, resource.name));
            removed += removeRegular(new File(directory, "." + resource.name + ".part"));
        }
        return removed;
    }

    private static long removeRegular(File file) throws IOException {
        if (!Files.isRegularFile(file.toPath(), LinkOption.NOFOLLOW_LINKS)) return 0;
        long size = file.length();
        Files.delete(file.toPath());
        return size;
    }

    private static void verifyMapping(BundledGame.Bundle bundle, File file) throws IOException {
        byte[] bytes;
        try (FileInputStream input = new FileInputStream(file)) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            int count;
            while ((count = input.read(buffer)) != -1) {
                if (output.size() + count > MAX_MANIFEST_BYTES) throw new IOException("APK 资源映射过大");
                output.write(buffer, 0, count);
            }
            bytes = output.toByteArray();
        }
        try {
            JSONObject mapping = new JSONObject(new String(bytes, StandardCharsets.UTF_8));
            JSONArray files = mapping.getJSONArray("files");
            if (mapping.getInt("version") != 1 || files.length() != bundle.files.size())
                throw new IOException("APK 资源映射与游戏清单不匹配");
            for (int index = 0; index < files.length(); index++) {
                JSONObject entry = files.getJSONObject(index);
                BundledGame.Resource resource = bundle.files.get(index);
                if (!entry.getString("name").equals(resource.name) || entry.getLong("size") != resource.size
                        || !entry.getString("sha256").equals(resource.sha256)
                        || entry.getLong("length") != resource.encodedSize
                        || entry.getLong("metadataLength") != resource.metadataSize
                        || !entry.getString("metadataSha256").equals(resource.metadataSha256))
                    throw new IOException("APK 资源映射与游戏清单不匹配");
            }
        } catch (JSONException error) { throw new IOException("无法读取 APK 资源映射", error); }
    }

    private static void checkCancelled(GameImporter.Progress progress) throws IOException {
        if (progress.cancelled()) throw new IOException("游戏资源准备已暂停，下次启动继续");
    }
}
