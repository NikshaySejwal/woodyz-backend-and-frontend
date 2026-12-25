package com.example.woodyzbackend.controller;

import com.example.woodyzbackend.dto.JwtResponse;
import com.example.woodyzbackend.dto.LoginRequest;
import com.example.woodyzbackend.dto.SignUpRequest;
import com.example.woodyzbackend.entity.User;
import com.example.woodyzbackend.security.JwtTokenProvider;
import com.example.woodyzbackend.service.PasswordResetService;
import com.example.woodyzbackend.service.UserService;
import java.util.Map;
import javax.validation.Valid;
import javax.validation.constraints.Email;
import javax.validation.constraints.NotBlank;
import javax.validation.constraints.Size;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.http.HttpHeaders;
import org.springframework.http.ResponseCookie;
import org.springframework.http.ResponseEntity;
import org.springframework.security.authentication.AuthenticationManager;
import org.springframework.security.authentication.UsernamePasswordAuthenticationToken;
import org.springframework.security.core.Authentication;
import org.springframework.security.core.context.SecurityContextHolder;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;
import javax.validation.Valid;

/**
 * REST controller for handling authentication requests.
 * Provides endpoints for user login and registration.
 * 
 * Connections:
 * - Integrates with `AuthenticationManager` for verifying credentials.
 * - Uses `JwtTokenProvider` to generate tokens upon successful authentication.
 * - Uses `UserService` for user lookups and registration logic.
 * - Uses `PasswordEncoder` for secure password handling.
 * - Exposed via `/api/auth/**` (publicly accessible).
 */
@RestController
@RequestMapping("/api/auth")
public class AuthController {

    @Autowired
    private AuthenticationManager authenticationManager;

    @Autowired
    private JwtTokenProvider jwtTokenProvider;

    @Autowired
    private UserService userService;

    @Autowired
    private PasswordEncoder passwordEncoder;

    @Autowired(required = false)
    private PasswordResetService passwordResetService;

    @Value("${app.security.require-https:false}")
    private boolean requireHttps;

    @Value("${app.jwtExpirationMs:3600000}")
    private long jwtExpirationMs;

    /**
     * Authenticates a user and returns a JWT token.
     * 
     * @param loginRequest The login credentials (username and password).
     * @return A `ResponseEntity` containing the `JwtResponse` with the token.
     */
    @PostMapping("/login")
    public ResponseEntity<?> authenticateUser(@Valid @RequestBody LoginRequest loginRequest) {
        Authentication authentication = authenticationManager.authenticate(
                new UsernamePasswordAuthenticationToken(loginRequest.getUsername(), loginRequest.getPassword()));

        SecurityContextHolder.getContext().setAuthentication(authentication);

        String token = jwtTokenProvider.generateToken(authentication);
        ResponseCookie cookie = ResponseCookie.from("woodyz_auth", token)
                .httpOnly(true)
                .secure(requireHttps)
                .sameSite("Lax")
                .path("/")
                .maxAge(jwtExpirationMs / 1000)
                .build();
        return ResponseEntity.ok()
                .header(HttpHeaders.SET_COOKIE, cookie.toString())
                .body(new JwtResponse(token));
    }

    @PostMapping("/logout")
    public ResponseEntity<Map<String, String>> logout() {
        ResponseCookie cleared = ResponseCookie.from("woodyz_auth", "")
                .httpOnly(true)
                .secure(requireHttps)
                .sameSite("Lax")
                .path("/")
                .maxAge(0)
                .build();
        return ResponseEntity.ok()
                .header(HttpHeaders.SET_COOKIE, cleared.toString())
                .body(Map.of("message", "Logged out"));
    }

    /**
     * Registers a new user in the system.
     * 
     * @param signUpRequest The user registration details.
     * @return A `ResponseEntity` indicating success or error.
     */
    @PostMapping("/signup")
    public ResponseEntity<?> registerUser(@Valid @RequestBody SignUpRequest signUpRequest) {
        if (signUpRequest.getWebsite() != null && !signUpRequest.getWebsite().isBlank()) {
            return ResponseEntity.badRequest().body("Invalid registration request");
        }
        if (userService.findByUsername(signUpRequest.getUsername()) != null) {
            return ResponseEntity.badRequest().body("Username is already taken");
        }
        
        User user = new User();
        user.setUsername(signUpRequest.getUsername());
        user.setEmail(signUpRequest.getEmail());
        user.setPassword(passwordEncoder.encode(signUpRequest.getPassword()));

        userService.saveUser(user);

        return ResponseEntity.ok("User registered successfully!");
    }

    /**
     * Initiates a password reset; always returns a generic 200 OK to prevent email enumeration.
     */
    @PostMapping("/forgot-password")
    public ResponseEntity<Map<String, String>> forgotPassword(@Valid @RequestBody ForgotPasswordRequest request) {
        if (request.getWebsite() != null && !request.getWebsite().isBlank()) {
            return ResponseEntity.badRequest().body(Map.of("message", "Invalid request"));
        }
        if (passwordResetService != null) {
            passwordResetService.initiateReset(request.getEmail());
        }
        return ResponseEntity.ok(Map.of("message", "If that email is registered, a password reset link has been sent."));
    }

    /**
     * Completes a password reset using a single-use token.
     */
    @PostMapping("/reset-password")
    public ResponseEntity<Map<String, String>> resetPassword(@Valid @RequestBody ResetPasswordRequest request) {
        if (passwordResetService == null
                || !passwordResetService.resetPassword(request.getToken(), request.getNewPassword(), passwordEncoder)) {
            return ResponseEntity.badRequest().body(Map.of("message", "Invalid or expired reset token."));
        }
        return ResponseEntity.ok(Map.of("message", "Password reset successfully."));
    }

    public static class ForgotPasswordRequest {
        @NotBlank
        @Email
        private String email;

        private String website;

        public String getEmail() { return email; }
        public void setEmail(String email) { this.email = email; }
        public String getWebsite() { return website; }
        public void setWebsite(String website) { this.website = website; }
    }

    public static class ResetPasswordRequest {
        @NotBlank
        private String token;

        @NotBlank
        @Size(min = 8, max = 100)
        private String newPassword;

        public String getToken() { return token; }
        public void setToken(String token) { this.token = token; }
        public String getNewPassword() { return newPassword; }
        public void setNewPassword(String newPassword) { this.newPassword = newPassword; }
    }
}
