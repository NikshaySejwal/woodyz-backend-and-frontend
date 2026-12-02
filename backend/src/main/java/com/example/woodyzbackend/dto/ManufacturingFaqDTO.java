package com.example.woodyzbackend.dto;

import javax.validation.constraints.NotBlank;
import javax.validation.constraints.Size;

public class ManufacturingFaqDTO {

    @NotBlank
    @Size(max = 300)
    private String question;

    @NotBlank
    @Size(max = 2000)
    private String answer;

    public String getQuestion() {
        return question;
    }

    public void setQuestion(String question) {
        this.question = question;
    }

    public String getAnswer() {
        return answer;
    }

    public void setAnswer(String answer) {
        this.answer = answer;
    }
}
