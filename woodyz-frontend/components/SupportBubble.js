import React, { useState } from 'react';
import api from '../lib/api';
import FormField from './ui/FormField';

const QUICK_TOPICS = ['Shipping & Delivery', 'Custom / Bulk Order', 'COD / Returns'];

export default function SupportBubble() {
  const [isOpen, setIsOpen] = useState(false);
  const [subject, setSubject] = useState('');
  const [message, setMessage] = useState('');
  const [website, setWebsite] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [success, setSuccess] = useState(false);
  const [errorMsg, setErrorMsg] = useState('');

  const whatsappNumber = (process.env.NEXT_PUBLIC_WHATSAPP_NUMBER || '').replace(/[^\d]/g, '');
  const whatsappUrl = whatsappNumber
    ? `https://wa.me/${whatsappNumber}?text=${encodeURIComponent('Hi WOODYZ, I have a question about a product or order.')}`
    : null;

  const handleSubmit = async (e) => {
    e.preventDefault();
    setSubmitting(true);
    setErrorMsg('');
    try {
      await api.post('/api/support/', { subject, message, website });
      setSuccess(true);
      setSubject('');
      setMessage('');
      setTimeout(() => {
        setSuccess(false);
        setIsOpen(false);
      }, 3000);
    } catch {
      setErrorMsg('Failed to send message. Please try again.');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="fixed bottom-24 sm:bottom-8 right-4 sm:right-8 z-[90]">
      {/* Form Popup */}
      {isOpen && (
        <div className="absolute bottom-20 right-0 w-80 md:w-96">
          <div className="relative">
            <div className="absolute -inset-2 bg-sage rounded-[40px] border-4 border-charcoal rotate-1 -z-10 shadow-[8px_8px_0px_0px_#3A322B]"></div>
            <div className="bg-white border-4 border-charcoal rounded-[32px] p-6">
              <div className="flex justify-between items-center mb-4">
                <h3 className="font-display text-xl font-black">Quick Support</h3>
                <button aria-label="Close help desk" onClick={() => setIsOpen(false)} className="min-w-[40px] min-h-[40px] flex items-center justify-center text-2xl hover:text-cedar transition-colors">
                  <iconify-icon icon="ph:x-bold"></iconify-icon>
                </button>
              </div>

              {whatsappUrl && (
                <a
                  href={whatsappUrl}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="mb-4 flex items-center justify-center gap-2 min-h-[44px] w-full rounded-2xl bg-[#25D366] text-charcoal border-2 border-charcoal font-black text-xs uppercase tracking-widest no-underline hover:opacity-90 transition-opacity"
                >
                  <iconify-icon icon="ph:whatsapp-logo-bold" class="text-lg"></iconify-icon>
                  Chat on WhatsApp
                </a>
              )}

              {success ? (
                <div className="py-8 text-center">
                  <iconify-icon icon="ph:paper-plane-tilt-bold" class="text-6xl text-sage mb-4"></iconify-icon>
                  <p className="font-black text-charcoal">Message Flown Away!</p>
                  <p className="text-xs font-bold text-charcoal/40 mt-2">We&apos;ll get back to you soon.</p>
                </div>
              ) : (
                <form onSubmit={handleSubmit} className="space-y-4">
                  <div className="flex flex-wrap gap-1.5">
                    {QUICK_TOPICS.map((topic) => (
                      <button
                        key={topic}
                        type="button"
                        onClick={() => setSubject(topic)}
                        className={`px-2.5 py-1 rounded-full border-2 border-charcoal text-[10px] font-black uppercase tracking-wider transition-colors ${
                          subject === topic ? 'bg-maple text-charcoal' : 'bg-cream text-charcoal/70 hover:bg-maple/30'
                        }`}
                      >
                        {topic}
                      </button>
                    ))}
                  </div>
                  {errorMsg && (
                    <p role="alert" className="text-xs font-bold text-red-600 bg-red-50 border border-red-300 rounded-xl p-2">
                      {errorMsg}
                    </p>
                  )}
                  <FormField
                    label="Subject"
                    id="support-subject"
                    required
                    value={subject}
                    onChange={(e) => setSubject(e.target.value)}
                    className="!px-4 !py-3 !rounded-xl !border-2 !text-sm"
                    placeholder="e.g. Shipping, Custom Order"
                  />
                  <FormField
                    label="Message"
                    id="support-message"
                    type="textarea"
                    required
                    value={message}
                    onChange={(e) => setMessage(e.target.value)}
                    className="!px-4 !py-3 !rounded-xl !border-2 !text-sm h-28"
                    placeholder="Ask about shipping, customization, or COD..."
                  />
                  <input
                    type="text"
                    name="website"
                    value={website}
                    onChange={(e) => setWebsite(e.target.value)}
                    tabIndex={-1}
                    autoComplete="off"
                    aria-hidden="true"
                    className="hidden"
                  />
                  <button
                    disabled={submitting}
                    className="w-full min-h-[44px] btn-pop bg-cedar text-white border-4 border-charcoal py-3 rounded-xl font-black text-xs uppercase tracking-widest disabled:opacity-50"
                  >
                    {submitting ? 'Sending...' : 'Send Message'}
                  </button>
                </form>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Bubble Button */}
      <button
        aria-label={isOpen ? 'Close help desk' : 'Contact support'}
        onClick={() => setIsOpen(!isOpen)}
        className={`w-14 h-14 sm:w-16 sm:h-16 rounded-full border-4 border-charcoal shadow-[6px_6px_0px_0px_#3A322B] flex items-center justify-center transition-all hover:scale-110 active:scale-95 ${isOpen ? 'bg-charcoal text-white' : 'bg-maple text-charcoal'}`}
      >
        <iconify-icon icon={isOpen ? "ph:x-bold" : "ph:chat-circle-dots-bold"} class="text-2xl sm:text-3xl"></iconify-icon>
      </button>
    </div>
  );
}
