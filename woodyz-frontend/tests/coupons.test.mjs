import test from 'node:test';
import assert from 'node:assert/strict';
import { calculateDiscountedTotal } from '../lib/coupons.mjs';

test('calculates coupon discount in INR paise without rounding away fractional rupees', () => {
  assert.equal(calculateDiscountedTotal(999.99, 15), 849.99);
  assert.equal(calculateDiscountedTotal(100, 10), 90);
});
