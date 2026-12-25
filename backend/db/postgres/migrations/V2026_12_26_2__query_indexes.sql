-- Add indexes for frequently queried lookup/filter columns.
-- Rollback:
--   DROP INDEX IF EXISTS idx_users_phone;
--   DROP INDEX IF EXISTS idx_reviews_product_id;
--   DROP INDEX IF EXISTS idx_support_tickets_user_id;
--   DROP INDEX IF EXISTS idx_support_tickets_status;

CREATE INDEX IF NOT EXISTS idx_users_phone ON users (phone);
CREATE INDEX IF NOT EXISTS idx_reviews_product_id ON reviews (product_id);
CREATE INDEX IF NOT EXISTS idx_support_tickets_user_id ON support_tickets (user_id);
CREATE INDEX IF NOT EXISTS idx_support_tickets_status ON support_tickets (status);
