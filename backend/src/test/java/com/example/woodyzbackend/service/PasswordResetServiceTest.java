package com.example.woodyzbackend.service;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.time.Instant;
import java.util.Base64;
import java.util.Optional;

import org.junit.jupiter.api.Test;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;
import org.springframework.test.util.ReflectionTestUtils;

import com.example.woodyzbackend.entity.PasswordResetToken;
import com.example.woodyzbackend.entity.User;
import com.example.woodyzbackend.repository.PasswordResetTokenRepository;
import com.example.woodyzbackend.repository.UserRepository;

class PasswordResetServiceTest {

    @Test
    void emailsHashedSingleUseResetToken() throws Exception {
        PasswordResetService service = new PasswordResetService();
        EmailService emailService = org.mockito.Mockito.mock(EmailService.class);
        PasswordResetTokenRepository tokenRepository = org.mockito.Mockito.mock(PasswordResetTokenRepository.class);
        UserRepository userRepository = org.mockito.Mockito.mock(UserRepository.class);
        User user = new User();
        user.setEmail("buyer@example.com");
        ReflectionTestUtils.setField(service, "emailService", emailService);
        ReflectionTestUtils.setField(service, "tokenRepository", tokenRepository);
        ReflectionTestUtils.setField(service, "userRepository", userRepository);
        when(userRepository.findByEmail(user.getEmail())).thenReturn(user);

        service.initiateReset(user.getEmail());

        org.mockito.ArgumentCaptor<PasswordResetToken> tokenCaptor =
                org.mockito.ArgumentCaptor.forClass(PasswordResetToken.class);
        verify(tokenRepository).save(tokenCaptor.capture());
        org.mockito.ArgumentCaptor<String> rawTokenCaptor = org.mockito.ArgumentCaptor.forClass(String.class);
        verify(emailService).sendPasswordResetEmail(org.mockito.ArgumentMatchers.eq(user.getEmail()), rawTokenCaptor.capture());
        String rawToken = rawTokenCaptor.getValue();
        String expectedHash = Base64.getUrlEncoder().withoutPadding().encodeToString(
                MessageDigest.getInstance("SHA-256").digest(rawToken.getBytes(StandardCharsets.UTF_8)));
        assertNotEquals(rawToken, tokenCaptor.getValue().getTokenHash());
        assertTrue(tokenCaptor.getValue().getTokenHash().equals(expectedHash));

        when(tokenRepository.findByTokenHash(expectedHash)).thenReturn(Optional.of(tokenCaptor.getValue()));
        BCryptPasswordEncoder encoder = new BCryptPasswordEncoder();
        assertTrue(service.resetPassword(rawToken, "new-password-123", encoder));
        assertFalse(service.resetPassword(rawToken, "another-password-123", encoder));
        verify(userRepository).save(user);
    }

    @Test
    void rejectsExpiredResetToken() {
        PasswordResetService service = new PasswordResetService();
        PasswordResetTokenRepository tokenRepository = org.mockito.Mockito.mock(PasswordResetTokenRepository.class);
        ReflectionTestUtils.setField(service, "tokenRepository", tokenRepository);
        String rawToken = "expired-token";
        String tokenHash;
        try {
            tokenHash = Base64.getUrlEncoder().withoutPadding().encodeToString(
                    MessageDigest.getInstance("SHA-256").digest(rawToken.getBytes(StandardCharsets.UTF_8)));
        } catch (Exception exception) {
            throw new AssertionError(exception);
        }
        PasswordResetToken expired = new PasswordResetToken();
        expired.setTokenHash(tokenHash);
        expired.setExpiresAt(Instant.now().minusSeconds(1));
        when(tokenRepository.findByTokenHash(tokenHash)).thenReturn(Optional.of(expired));

        assertFalse(service.resetPassword(rawToken, "new-password-123", new BCryptPasswordEncoder()));
    }
}
