-- Aurora DSQL requires CREATE INDEX ASYNC.
-- For local PostgreSQL 17 testing, strip the ASYNC keyword when applying.

CREATE INDEX ASYNC idx_users_phone ON users (phone);
CREATE INDEX ASYNC idx_password_reset_user_id ON password_reset_tokens (user_id);
CREATE INDEX ASYNC idx_password_reset_expires_at ON password_reset_tokens (expires_at);
CREATE INDEX ASYNC idx_products_category ON products (category);
CREATE INDEX ASYNC idx_products_published ON products (published);
CREATE INDEX ASYNC idx_reviews_product_id ON reviews (product_id);
CREATE INDEX ASYNC idx_orders_user_id ON orders (user_id);
CREATE INDEX ASYNC idx_orders_status ON orders (status);
CREATE INDEX ASYNC idx_support_tickets_user_id ON support_tickets (user_id);
CREATE INDEX ASYNC idx_support_tickets_status ON support_tickets (status);
CREATE INDEX ASYNC idx_stock_movements_item_created ON stock_movements (inventory_item_id, created_at DESC);
CREATE INDEX ASYNC idx_parties_normalized_phone ON parties (normalized_phone);
CREATE INDEX ASYNC idx_parties_normalized_email ON parties (normalized_email);
CREATE INDEX ASYNC idx_billing_payments_invoice_date ON billing_payments (invoice_id, payment_date DESC);
CREATE INDEX ASYNC idx_business_expenses_date ON business_expenses (expense_date DESC);
CREATE INDEX ASYNC idx_rate_limits_expires_at ON rate_limits (expires_at);
