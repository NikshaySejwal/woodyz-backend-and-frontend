package com.example.woodyzbackend.service;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.UUID;

import javax.imageio.ImageIO;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.springframework.mock.web.MockMultipartFile;

class ProductImageStorageServiceTest {

    @TempDir
    Path uploadDirectory;

    @Test
    void resolvesOnlyStoredUuidNamedImages() throws Exception {
        ProductImageStorageService storage = new ProductImageStorageService(uploadDirectory.toString());
        String filename = UUID.randomUUID() + ".png";
        Path storedImage = uploadDirectory.resolve(filename);
        Files.write(storedImage, new byte[] {1, 2, 3});

        assertEquals(storedImage, storage.findStoredImage(filename));
        assertNull(storage.findStoredImage("../outside.png"));
        assertNull(storage.findStoredImage(UUID.randomUUID() + ".svg"));
        assertNull(storage.findStoredImage(UUID.randomUUID() + ".gif"));
    }

    @Test
    void rejectsFakeImageContainingCode() {
        ProductImageStorageService storage = new ProductImageStorageService(uploadDirectory.toString());
        MockMultipartFile fake = new MockMultipartFile(
                "file", "shell.png", "image/png",
                "<?php echo 'pwned'; ?>".getBytes(StandardCharsets.UTF_8));

        assertThrows(IllegalArgumentException.class, () -> storage.store(fake));
    }

    @Test
    void reencodesValidPngAndStripsTrailingPayload() throws Exception {
        ProductImageStorageService storage = new ProductImageStorageService(uploadDirectory.toString());
        BufferedImage image = new BufferedImage(4, 4, BufferedImage.TYPE_INT_RGB);
        ByteArrayOutputStream png = new ByteArrayOutputStream();
        assertTrue(ImageIO.write(image, "png", png));
        String marker = "EMBEDDED_SCRIPT_PAYLOAD_MARKER";
        png.write(marker.getBytes(StandardCharsets.UTF_8));

        MockMultipartFile upload = new MockMultipartFile(
                "file", "toy.png", "image/png", png.toByteArray());
        String url = storage.store(upload);

        assertTrue(url.endsWith(".png"));
        String filename = url.substring("/uploads/".length());
        byte[] saved = Files.readAllBytes(uploadDirectory.resolve(filename));
        String savedText = new String(saved, StandardCharsets.ISO_8859_1);
        assertFalse(savedText.contains(marker));
    }

    @Test
    void rejectsOversizedUpload() {
        ProductImageStorageService storage = new ProductImageStorageService(uploadDirectory.toString());
        byte[] oversized = new byte[5 * 1024 * 1024 + 1];
        MockMultipartFile upload = new MockMultipartFile("file", "big.png", "image/png", oversized);

        assertThrows(IllegalArgumentException.class, () -> storage.store(upload));
    }
}
