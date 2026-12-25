package com.example.woodyzbackend.service;

import com.sendgrid.Method;
import com.sendgrid.Request;
import com.sendgrid.Response;
import com.sendgrid.SendGrid;
import com.sendgrid.helpers.mail.Mail;
import com.sendgrid.helpers.mail.objects.Content;
import com.sendgrid.helpers.mail.objects.Email;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Service;

@Service
public class EmailService {

    private static final Logger LOGGER = LoggerFactory.getLogger(EmailService.class);

    private final SendGrid sendGrid;
    private final String frontendOrigin;

    @Autowired
    public EmailService(SendGrid sendGrid,
            @Value("${app.frontendOrigin:https://woodyz.in}") String frontendOrigin) {
        this.sendGrid = sendGrid;
        this.frontendOrigin = frontendOrigin.replaceAll("/+$", "");
    }

    public void sendOrderConfirmationEmail(String toEmail, Long orderId) {
        Email from = new Email("noreply@woodyz.com");
        Email to = new Email(toEmail);
        String subject = "Order Confirmation - Woodyz Eco-Toys";
        Content content = new Content("text/plain", 
            "Thank you for your order! Your order ID is: #" + orderId + 
            "\n\nWe are currently preparing your handcrafted treasures for shipment." +
            "\n\nHappy Playing,\nThe Woodyz Team");

        Mail mail = new Mail(from, subject, to, content);

        Request request = new Request();
        try {
            request.setMethod(Method.POST);
            request.setEndpoint("mail/send");
            request.setBody(mail.build());
            Response response = sendGrid.api(request);
            LOGGER.info("event=order_confirmation_email orderId={} status={}", orderId, response.getStatusCode());
        } catch (Exception ex) {
            LOGGER.error("event=order_confirmation_email_failed orderId={} errorType={}",
                    orderId, ex.getClass().getSimpleName());
        }
    }

    public void sendPasswordResetEmail(String toEmail, String token) {
        Email from = new Email("noreply@woodyz.com");
        Email to = new Email(toEmail);
        String resetUrl = frontendOrigin + "/auth/reset-password?token=" + token;
        Content content = new Content("text/plain", "Use this link to reset your WOODYZ password. "
                + "The link expires in 30 minutes and can be used once:\n\n" + resetUrl
                + "\n\nIf you did not request this, ignore this email.");
        Mail mail = new Mail(from, "Reset your WOODYZ password", to, content);
        Request request = new Request();
        try {
            request.setMethod(Method.POST);
            request.setEndpoint("mail/send");
            request.setBody(mail.build());
            Response response = sendGrid.api(request);
            if (response.getStatusCode() < 200 || response.getStatusCode() >= 300) {
                throw new IllegalStateException("SendGrid returned status " + response.getStatusCode());
            }
        } catch (Exception ex) {
            throw new IllegalStateException("Unable to send password reset email", ex);
        }
    }
}
