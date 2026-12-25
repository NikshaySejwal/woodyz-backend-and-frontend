package com.example.woodyzbackend.service;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Iterator;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;

import javax.imageio.ImageIO;
import javax.imageio.ImageReader;
import javax.imageio.stream.ImageInputStream;

import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Service;
import org.springframework.web.multipart.MultipartFile;

@Service
public class ProductImageStorageService {

    private static final long MAX_FILE_BYTES = 5L * 1024L * 1024L;
    private static final Map<String, String> FORMAT_EXTENSIONS = Map.of(
            "jpeg", "jpg",
            "jpg", "jpg",
            "png", "png",
            "gif", "gif"
    );

    private final Path uploadDirectory;

    public ProductImageStorageService(@Value("${app.upload-dir:./data/uploads}") String uploadDir) {
        this.uploadDirectory = Paths.get(uploadDir).toAbsolutePath().normalize();
    }

    public String store(MultipartFile file) throws IOException {
        if (file == null || file.isEmpty()) {
            throw new IllegalArgumentException("Image file is required");
        }
        if (file.getSize() > MAX_FILE_BYTES) {
            throw new IllegalArgumentException("Image file exceeds the 5MB limit");
        }
        BufferedImage image;
        String format;
        try (InputStream input = file.getInputStream();
             ImageInputStream imageInput = ImageIO.createImageInputStream(input)) {
            if (imageInput == null) {
                throw new IllegalArgumentException("Uploaded file is not a valid image");
            }
            Iterator<ImageReader> readers = ImageIO.getImageReaders(imageInput);
            if (!readers.hasNext()) {
                throw new IllegalArgumentException("Only JPEG, PNG, and GIF images are supported");
            }
            ImageReader reader = readers.next();
            try {
                String detected = reader.getFormatName().toLowerCase(Locale.ROOT);
                if (!FORMAT_EXTENSIONS.containsKey(detected)) {
                    throw new IllegalArgumentException("Only JPEG, PNG, and GIF images are supported");
                }
                format = "jpg".equals(detected) ? "jpeg" : detected;
                reader.setInput(imageInput, true, true);
                image = reader.read(0);
            } finally {
                reader.dispose();
            }
        }
        if (image == null) {
            throw new IllegalArgumentException("Uploaded file is not a valid image");
        }
        String extension = FORMAT_EXTENSIONS.get(format);
        Files.createDirectories(uploadDirectory);
        String filename = UUID.randomUUID() + "." + extension;
        Path destination = uploadDirectory.resolve(filename).normalize();
        if (!destination.getParent().equals(uploadDirectory)) {
            throw new IOException("Invalid image destination");
        }
        // Re-encode decoded pixels so embedded payloads, metadata, and trailing bytes are stripped.
        if (!ImageIO.write(image, format, destination.toFile())) {
            Files.deleteIfExists(destination);
            throw new IOException("Unable to encode uploaded image");
        }
        return "/uploads/" + filename;
    }

    public Path findStoredImage(String filename) {
        int extensionSeparator = filename.lastIndexOf('.');
        if (extensionSeparator <= 0) {
            return null;
        }
        String id = filename.substring(0, extensionSeparator);
        String extension = filename.substring(extensionSeparator + 1).toLowerCase(Locale.ROOT);
        if (!FORMAT_EXTENSIONS.containsValue(extension)) {
            return null;
        }
        try {
            if (!UUID.fromString(id).toString().equals(id)) {
                return null;
            }
        } catch (IllegalArgumentException exception) {
            return null;
        }
        Path image = uploadDirectory.resolve(filename).normalize();
        if (!image.getParent().equals(uploadDirectory) || !Files.isRegularFile(image, LinkOption.NOFOLLOW_LINKS)) {
            return null;
        }
        return image;
    }
}
