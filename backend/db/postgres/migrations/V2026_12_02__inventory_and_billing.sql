ALTER TABLE manufacturing_invoices
    ALTER COLUMN estimate_id DROP NOT NULL,
    ADD COLUMN IF NOT EXISTS doc_type varchar(20) NOT NULL DEFAULT 'INVOICE',
    ADD COLUMN IF NOT EXISTS party_id bigint,
    ADD COLUMN IF NOT EXISTS order_id bigint,
    ADD COLUMN IF NOT EXISTS job_id bigint,
    ADD COLUMN IF NOT EXISTS invoice_date date NOT NULL DEFAULT CURRENT_DATE,
    ADD COLUMN IF NOT EXISTS billing_address text,
    ADD COLUMN IF NOT EXISTS shipping_address text,
    ADD COLUMN IF NOT EXISTS customer_state_code varchar(2),
    ADD COLUMN IF NOT EXISTS discount_total numeric(14,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS amount_paid numeric(14,2) NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS balance_due numeric(14,2) NOT NULL DEFAULT 0;

UPDATE manufacturing_invoices
SET balance_due = total
WHERE amount_paid = 0 AND status IN ('ISSUED', 'PARTIALLY_PAID');

CREATE TABLE IF NOT EXISTS inventory_items (
    id bigserial PRIMARY KEY,
    sku varchar(80) NOT NULL UNIQUE,
    name varchar(160) NOT NULL,
    item_type varchar(32) NOT NULL CHECK (item_type IN ('FINISHED_GOOD', 'RAW_MATERIAL')),
    category varchar(100) NOT NULL,
    unit varchar(20) NOT NULL CHECK (unit IN ('pcs', 'sqft', 'kg', 'sheet')),
    current_stock numeric(14,3) NOT NULL DEFAULT 0,
    reserved_stock numeric(14,3) NOT NULL DEFAULT 0,
    reorder_level numeric(14,3) NOT NULL DEFAULT 0,
    unit_cost numeric(14,2) NOT NULL DEFAULT 0,
    product_id bigint REFERENCES products(id) ON DELETE SET NULL,
    version bigint,
    updated_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS stock_movements (
    id bigserial PRIMARY KEY,
    inventory_item_id bigint NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT,
    movement_type varchar(32) NOT NULL,
    quantity_delta numeric(14,3) NOT NULL,
    reason varchar(500) NOT NULL,
    reference_type varchar(40),
    reference_id bigint,
    actor_username varchar(120) NOT NULL,
    created_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_stock_movements_item_created
    ON stock_movements (inventory_item_id, created_at DESC);

CREATE TABLE IF NOT EXISTS parties (
    id bigserial PRIMARY KEY,
    party_type varchar(20) NOT NULL CHECK (party_type IN ('CUSTOMER', 'SUPPLIER', 'BOTH')),
    name varchar(160) NOT NULL,
    business_name varchar(160),
    phone varchar(40),
    email varchar(254),
    normalized_phone varchar(40),
    normalized_email varchar(254),
    gstin varchar(15),
    billing_address text,
    shipping_address text,
    state_code varchar(2),
    opening_balance numeric(14,2) NOT NULL DEFAULT 0,
    notes text
);
CREATE INDEX IF NOT EXISTS idx_parties_normalized_phone ON parties (normalized_phone);
CREATE INDEX IF NOT EXISTS idx_parties_normalized_email ON parties (normalized_email);

CREATE TABLE IF NOT EXISTS purchase_orders (
    id bigserial PRIMARY KEY,
    po_number varchar(24) UNIQUE,
    supplier_id bigint NOT NULL REFERENCES parties(id) ON DELETE RESTRICT,
    status varchar(24) NOT NULL DEFAULT 'DRAFT',
    expected_date date,
    subtotal numeric(14,2) NOT NULL DEFAULT 0,
    tax_total numeric(14,2) NOT NULL DEFAULT 0,
    grand_total numeric(14,2) NOT NULL DEFAULT 0,
    created_at timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS purchase_order_lines (
    id bigserial PRIMARY KEY,
    purchase_order_id bigint NOT NULL REFERENCES purchase_orders(id) ON DELETE RESTRICT,
    inventory_item_id bigint NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT,
    item_name varchar(160) NOT NULL,
    quantity numeric(14,3) NOT NULL,
    received_quantity numeric(14,3) NOT NULL DEFAULT 0,
    unit_cost numeric(14,2) NOT NULL,
    tax_rate_percent numeric(5,2) NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS billing_payments (
    id bigserial PRIMARY KEY,
    invoice_id bigint NOT NULL REFERENCES manufacturing_invoices(id) ON DELETE RESTRICT,
    party_id bigint REFERENCES parties(id) ON DELETE RESTRICT,
    payment_date date NOT NULL,
    amount numeric(14,2) NOT NULL,
    method varchar(24) NOT NULL,
    reference_no varchar(120),
    notes text,
    actor_username varchar(120) NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_billing_payments_invoice_date
    ON billing_payments (invoice_id, payment_date DESC);

CREATE TABLE IF NOT EXISTS business_expenses (
    id bigserial PRIMARY KEY,
    expense_date date NOT NULL,
    category varchar(100) NOT NULL,
    supplier_id bigint REFERENCES parties(id) ON DELETE RESTRICT,
    amount numeric(14,2) NOT NULL,
    gst_amount numeric(14,2) NOT NULL DEFAULT 0,
    payment_method varchar(24) NOT NULL,
    reference_no varchar(120),
    notes text,
    actor_username varchar(120) NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_business_expenses_date ON business_expenses (expense_date DESC);
