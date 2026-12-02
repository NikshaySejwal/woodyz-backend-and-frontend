package com.example.woodyzbackend.service;

import com.example.woodyzbackend.entity.PasswordResetToken;
import com.example.woodyzbackend.entity.User;
import com.example.woodyzbackend.repository.PasswordResetTokenRepository;
import com.example.woodyzbackend.repository.UserRepository;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Service;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.transaction.annotation.Transactional;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.time.Instant;
import java.util.Base64;
import java.util.Optional;

@Service
public class PasswordResetService {

    private static final Logger LOGGER = LoggerFactory.getLogger(PasswordResetService.class);
    private static final long EXPIRATION_MINUTES = 30L;

    @Autowired
    private EmailService emailService;

    @Autowired
    private PasswordResetTokenRepository tokenRepository;

    @Autowired
    private UserRepository userRepository;

    private String hashToken(String token) {
        try {
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            byte[] hashed = digest.digest(token.getBytes(StandardCharsets.UTF_8));
            return Base64.getUrlEncoder().withoutPadding().encodeToString(hashed);
        } catch (Exception e) {
            throw new IllegalStateException("Unable to hash token", e);
        }
    }

    public void initiateReset(String email) {
        User user = userRepository.findByEmail(email);
        // Always respond with success to avoid enumeration
        if (user == null) {
            return;
        }
        // Generate high‑entropy token
        SecureRandom sr = new SecureRandom();
        byte[] bytes = new byte[32];
        sr.nextBytes(bytes);
        String rawToken = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes);
        String tokenHash = hashToken(rawToken);
        PasswordResetToken prt = new PasswordResetToken();
        prt.setUser(user);
        prt.setTokenHash(tokenHash);
        prt.setExpiresAt(Instant.now().plusSeconds(EXPIRATION_MINUTES * 60));
        prt.setUsed(false);
        tokenRepository.save(prt);
        try {
            emailService.sendPasswordResetEmail(user.getEmail(), rawToken);
        } catch (RuntimeException exception) {
            // Keep the public response identical for registered and unknown addresses.
            LOGGER.warn("Unable to send a password reset email");
        }
    }

    @Transactional
    public boolean resetPassword(String rawToken, String newPassword, PasswordEncoder encoder) {
        String tokenHash = hashToken(rawToken);
        Optional<PasswordResetToken> opt = tokenRepository.findByTokenHash(tokenHash);
        if (opt.isEmpty()) {
            return false;
        }
        PasswordResetToken prt = opt.get();
        if (prt.isUsed() || prt.getExpiresAt().isBefore(Instant.now())) {
            return false;
        }
        User user = prt.getUser();
        user.setPassword(encoder.encode(newPassword));
        userRepository.save(user);
        prt.setUsed(true);
        tokenRepository.save(prt);
        return true;
    }
}
