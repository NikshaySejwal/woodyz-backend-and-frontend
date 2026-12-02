package com.example.woodyzbackend.dto;

import java.util.ArrayList;
import java.util.List;

import javax.validation.Valid;
import javax.validation.constraints.NotBlank;
import javax.validation.constraints.Size;

public class ManufacturingPageContentDTO {

    @NotBlank
    @Size(max = 200)
    private String headline;

    @NotBlank
    @Size(max = 3000)
    private String intro;

    @Size(max = 30)
    private List<@NotBlank @Size(max = 160) String> capabilities = new ArrayList<>();

    @Size(max = 30)
    private List<@NotBlank @Size(max = 160) String> categories = new ArrayList<>();

    @Size(max = 20)
    private List<@NotBlank @Size(max = 500) String> gallery = new ArrayList<>();

    @Valid
    @Size(max = 20)
    private List<ManufacturingFaqDTO> faqs = new ArrayList<>();

    @Size(max = 200)
    private String contactCta;

    public String getHeadline() {
        return headline;
    }

    public void setHeadline(String headline) {
        this.headline = headline;
    }

    public String getIntro() {
        return intro;
    }

    public void setIntro(String intro) {
        this.intro = intro;
    }

    public List<String> getCapabilities() {
        return capabilities;
    }

    public void setCapabilities(List<String> capabilities) {
        this.capabilities = capabilities;
    }

    public List<String> getCategories() {
        return categories;
    }

    public void setCategories(List<String> categories) {
        this.categories = categories;
    }

    public List<String> getGallery() {
        return gallery;
    }

    public void setGallery(List<String> gallery) {
        this.gallery = gallery;
    }

    public List<ManufacturingFaqDTO> getFaqs() {
        return faqs;
    }

    public void setFaqs(List<ManufacturingFaqDTO> faqs) {
        this.faqs = faqs;
    }

    public String getContactCta() {
        return contactCta;
    }

    public void setContactCta(String contactCta) {
        this.contactCta = contactCta;
    }
}
