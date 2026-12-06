package com.example.woodyzbackend.dto;

import javax.validation.constraints.NotBlank;
import javax.validation.constraints.Size;

public class CouponValidationRequest {

    @NotBlank
    @Size(max = 80)
    private String code;

    public String getCode() {
        return code;
    }

    public void setCode(String code) {
        this.code = code == null ? null : code.trim();
    }
}
