package com.example.woodyzbackend.config;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import org.junit.jupiter.api.Test;
import org.springframework.web.server.ResponseStatusException;

class PaginationTest {

    @Test
    void appliesStableIdSortAndAcceptsMaximumPageSize() {
        var request = Pagination.request(2, 100);

        assertEquals(2, request.getPageNumber());
        assertEquals(100, request.getPageSize());
        assertEquals("id", request.getSort().iterator().next().getProperty());
    }

    @Test
    void rejectsNegativePageAndOversizedPage() {
        assertThrows(ResponseStatusException.class, () -> Pagination.request(-1, 10));
        assertThrows(ResponseStatusException.class, () -> Pagination.request(0, 101));
    }
}
