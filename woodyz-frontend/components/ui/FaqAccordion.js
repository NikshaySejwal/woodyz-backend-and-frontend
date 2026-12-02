const DEFAULT_FAQS = [
  {
    question: 'Shipping & Delivery',
    answer:
      'Orders are handcrafted and dispatched within 2-3 business days. Standard delivery takes 4-7 business days across India, with live tracking available in My Orders.',
  },
  {
    question: 'Returns & Replacement',
    answer:
      'If your wooden toy arrives damaged or defective, request a free replacement or return within 7 days of delivery via the Help Desk bubble or your order page.',
  },
  {
    question: 'Cash on Delivery & Payments',
    answer:
      'We accept UPI, cards, net banking, and Cash on Delivery (where enabled at checkout). All online payments are encrypted and processed securely.',
  },
  {
    question: 'Custom & Bulk Orders',
    answer:
      'Looking for custom branding, school sets, or bulk manufacturing? Visit our Manufacturing page or message us directly via the support button for a tailored quote.',
  },
];

/**
 * Accessible native <details> FAQ accordion.
 */
export default function FaqAccordion({ items = DEFAULT_FAQS, title = 'Frequently Asked Questions' }) {
  return (
    <section className="mt-12 bg-white border-4 border-charcoal rounded-[32px] p-6 sm:p-8 shadow-[8px_8px_0px_0px_#3A322B]">
      <h2 className="font-display text-2xl sm:text-3xl font-black text-charcoal mb-6">
        {title}
      </h2>
      <div className="divide-y-2 divide-charcoal/10">
        {items.map((item) => (
          <details key={item.question} className="group py-4">
            <summary className="flex items-center justify-between gap-4 cursor-pointer list-none font-black text-base text-charcoal min-h-[44px] select-none hover:text-cedar transition-colors">
              <span>{item.question}</span>
              <iconify-icon
                icon="ph:caret-down-bold"
                class="text-lg shrink-0 transition-transform group-open:rotate-180"
              ></iconify-icon>
            </summary>
            <p className="pt-2 pb-1 text-sm font-medium text-charcoal/70 leading-relaxed">
              {item.answer}
            </p>
          </details>
        ))}
      </div>
    </section>
  );
}
