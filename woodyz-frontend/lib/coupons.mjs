export function calculateDiscountedTotal(total, discountPercent) {
  const discount = Math.round(total * discountPercent) / 100;
  return Math.max(0, Math.round((total - discount) * 100) / 100);
}
