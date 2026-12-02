package com.example.woodyzbackend.controller;

import org.springframework.core.io.ClassPathResource;
import org.springframework.http.MediaType;
import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Controller;
import org.springframework.web.bind.annotation.GetMapping;

import java.io.IOException;
import java.io.InputStream;

/**
 * Serves static legal pages.
 */
@Controller
public class StaticPageController {

    private ResponseEntity<byte[]> serve(String filename, MediaType type) throws IOException {
        ClassPathResource resource = new ClassPathResource("static/" + filename);
        try (InputStream is = resource.getInputStream()) {
            byte[] bytes = is.readAllBytes();
            return ResponseEntity.ok()
                    .contentType(type)
                    .body(bytes);
        }
    }

    @GetMapping(value = "/privacy-policy", produces = MediaType.TEXT_HTML_VALUE)
    public ResponseEntity<byte[]> privacyPolicy() throws IOException {
        return serve("privacy-policy.html", MediaType.TEXT_HTML);
    }

    @GetMapping(value = "/terms-and-conditions", produces = MediaType.TEXT_HTML_VALUE)
    public ResponseEntity<byte[]> termsAndConditions() throws IOException {
        return serve("terms-and-conditions.html", MediaType.TEXT_HTML);
    }
}
