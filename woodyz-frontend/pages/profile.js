import { useEffect, useState } from 'react';
import Head from 'next/head';
import Link from 'next/link';
import { useAuthGuard } from '../hooks/useAuthGuard';
import LoadingScreen from '../components/ui/LoadingScreen';
import api from '../lib/api';
import PaginationControls from '../components/ui/PaginationControls';

export default function UserProfile() {
  const { user, isReady } = useAuthGuard();
  const [reviews, setReviews] = useState([]);
  const [tickets, setTickets] = useState([]);
  const [ticketPage, setTicketPage] = useState(0);
  const [ticketPageInfo, setTicketPageInfo] = useState({ totalPages: 0, totalElements: 0 });
  const [fetching, setFetching] = useState(true);
  const [isEditing, setIsEditing] = useState(false);
  const [editForm, setEditForm] = useState({ phone: '', address: '' });
  const [profileErrors, setProfileErrors] = useState({});
  const [profileStatus, setProfileStatus] = useState(null);
  const [savingProfile, setSavingProfile] = useState(false);

  useEffect(() => {
    if (user) {
      setEditForm({ phone: user.phone || '', address: user.address || '' });
    }
  }, [user]);

  const handleUpdateProfile = async (e) => {
    e.preventDefault();
    setProfileStatus(null);
    const next = {};
    const phoneTrimmed = editForm.phone.trim();
    if (phoneTrimmed && !/^\+?[0-9\s()-]{7,18}$/.test(phoneTrimmed)) {
      next.phone = 'Please enter a valid phone number (7-18 digits).';
    }
    if (editForm.address.trim() && editForm.address.trim().length < 8) {
      next.address = 'Please enter a complete delivery address (at least 8 characters).';
    }
    setProfileErrors(next);
    if (Object.keys(next).length > 0) return;

    setSavingProfile(true);
    try {
      await api.put('/api/user/profile', {
        phone: phoneTrimmed,
        address: editForm.address.trim(),
      });
      setProfileStatus({ type: 'success', text: 'Profile updated! Refreshing...' });
      setTimeout(() => window.location.reload(), 600);
    } catch (error) {
      console.error('Failed to update profile', error);
      setProfileStatus({
        type: 'error',
        text: error?.response?.data?.message || 'Failed to update profile. Please try again.',
      });
    } finally {
      setSavingProfile(false);
    }
  };

  useEffect(() => {
    if (isReady) fetchProfileData(ticketPage);
  }, [isReady, user, ticketPage]);

  const fetchProfileData = async (page = ticketPage) => {
    try {
      const [reviewsRes, ticketsRes] = await Promise.all([
        api.get('/api/reviews/user'),
        api.get('/api/support/user', { params: { page, size: 20 } })
      ]);
      setReviews(reviewsRes.data);
      setTickets(ticketsRes.data.items || []);
      setTicketPageInfo(ticketsRes.data);
    } catch (error) {
      console.error('Failed to fetch profile data', error);
    } finally {
      setFetching(false);
    }
  };

  if (!isReady || fetching) return <LoadingScreen message="Gathering your treasures..." />;

  return (
    <>
      <Head>
        <title>My Adventure Profile | WOODYZ</title>
      </Head>

      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <header className="mb-16">
            <div className="flex flex-col md:flex-row md:items-end justify-between gap-8">
              <div className="flex items-center gap-8">
                <div className="w-24 h-24 bg-maple rounded-[40px] border-4 border-charcoal flex items-center justify-center text-white text-4xl font-black shadow-[8px_8px_0px_0px_#3A322B]">
                  {user.username?.charAt(0)?.toUpperCase() || '?'}
                </div>
                <div>
                  <p className="text-xs font-black uppercase tracking-[0.3em] text-cedar mb-2">Explorer Profile</p>
                  <h1 className="font-display text-6xl font-black text-3d mb-1">{user.username || 'Explorer'}</h1>
                  <p className="text-lg font-bold text-charcoal/40">{user.email}</p>
                </div>
              </div>
              <div className="flex gap-4">
                <Link href="/orders" className="btn-pop bg-white text-charcoal border-4 border-charcoal px-8 py-4 rounded-2xl font-black text-xs uppercase tracking-widest no-underline flex items-center gap-2">
                  <iconify-icon icon="ph:shopping-bag-bold"></iconify-icon>
                  My Orders
                </Link>
                <button onClick={() => setIsEditing(true)} className="btn-pop bg-cream text-charcoal border-4 border-charcoal px-4 py-4 rounded-2xl font-black text-xs uppercase tracking-widest">
                  <iconify-icon icon="ph:pencil-simple-bold" class="text-xl"></iconify-icon>
                </button>
              </div>
            </div>
            
            {(user.address || user.phone) && (
              <div className="mt-8 flex flex-col md:flex-row gap-6">
                {user.phone && (
                  <div className="flex items-center gap-3">
                    <div className="w-10 h-10 bg-cream rounded-xl border-2 border-charcoal flex items-center justify-center">
                      <iconify-icon icon="ph:phone-bold" class="text-lg"></iconify-icon>
                    </div>
                    <div>
                      <p className="text-[10px] font-black uppercase tracking-widest text-cedar">Phone</p>
                      <p className="font-bold">{user.phone}</p>
                    </div>
                  </div>
                )}
                {user.address && (
                  <div className="flex items-center gap-3">
                    <div className="w-10 h-10 bg-cream rounded-xl border-2 border-charcoal flex items-center justify-center">
                      <iconify-icon icon="ph:map-pin-bold" class="text-lg"></iconify-icon>
                    </div>
                    <div>
                      <p className="text-[10px] font-black uppercase tracking-widest text-cedar">Address</p>
                      <p className="font-bold">{user.address}</p>
                    </div>
                  </div>
                )}
              </div>
            )}
          </header>

          <div className="grid lg:grid-cols-2 gap-12">
            {/* My Reviews */}
            <div className="space-y-8">
              <div className="flex items-center justify-between">
                <h2 className="font-display text-3xl font-black">My Treasure Talk</h2>
                <span className="text-[10px] font-black uppercase tracking-widest text-charcoal/40">{reviews.length} Reviews</span>
              </div>
              
              <div className="space-y-6">
                {reviews.length === 0 ? (
                  <div className="bg-white border-4 border-dashed border-charcoal/10 rounded-[40px] p-12 text-center">
                    <iconify-icon icon="ph:chat-circle-dots-bold" class="text-5xl text-charcoal/10 mb-4"></iconify-icon>
                    <p className="font-bold text-charcoal/40">No magic shared yet!</p>
                  </div>
                ) : (
                  reviews.map(review => (
                    <div key={review.id} className="bg-white border-4 border-charcoal rounded-[32px] p-6 shadow-[6px_6px_0px_0px_#3A322B]">
                      <div className="flex justify-between items-start mb-4">
                        <div>
                          <p className="text-[10px] font-black uppercase tracking-widest text-cedar mb-1">Product #{review.productId}</p>
                          <div className="flex text-orange">
                            {[...Array(review.rating)].map((_, i) => (
                              <iconify-icon key={i} icon="ph:star-fill"></iconify-icon>
                            ))}
                          </div>
                        </div>
                        <p className="text-[10px] font-black uppercase tracking-widest text-charcoal/30">
                          {new Date(review.createdAt).toLocaleDateString()}
                        </p>
                      </div>
                      <p className="font-bold text-charcoal/80 leading-relaxed italic">"{review.comment}"</p>
                    </div>
                  ))
                )}
              </div>
            </div>

            {/* My Support Tickets */}
            <div className="space-y-8">
              <div className="flex items-center justify-between">
                <h2 className="font-display text-3xl font-black">Help Requests</h2>
                <span className="text-[10px] font-black uppercase tracking-widest text-charcoal/40">{ticketPageInfo.totalElements} Tickets</span>
              </div>

              <div className="space-y-6">
                {tickets.length === 0 ? (
                  <div className="bg-white border-4 border-dashed border-charcoal/10 rounded-[40px] p-12 text-center">
                    <iconify-icon icon="ph:lifebuoy-bold" class="text-5xl text-charcoal/10 mb-4"></iconify-icon>
                    <p className="font-bold text-charcoal/40">Clear skies! No open issues.</p>
                  </div>
                ) : (
                  tickets.map(ticket => (
                    <div key={ticket.id} className="bg-white border-4 border-charcoal rounded-[32px] p-6 shadow-[6px_6px_0px_0px_#3A322B]">
                      <div className="flex justify-between items-start mb-4">
                        <h3 className="font-black text-sm uppercase tracking-widest">{ticket.subject}</h3>
                        <span className={`px-3 py-1 rounded-full text-[10px] font-black uppercase border-2 ${ticket.status === 'Open' ? 'bg-orange/10 text-orange border-orange/20' : 'bg-sage/10 text-sage border-sage/20'}`}>
                          {ticket.status}
                        </span>
                      </div>
                      <p className="text-xs font-bold text-charcoal/60 mb-4 line-clamp-2">{ticket.message}</p>
                      <p className="text-[10px] font-black uppercase tracking-widest text-charcoal/30">
                        Submitted {new Date(ticket.createdAt).toLocaleDateString()}
                      </p>
                    </div>
                  ))
                )}
              </div>
              <PaginationControls page={ticketPage} totalPages={ticketPageInfo.totalPages} onPageChange={setTicketPage} />
            </div>
          </div>
        </div>
      </section>

      {isEditing && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
          <div className="absolute inset-0 bg-charcoal/40 backdrop-blur-sm" onClick={() => setIsEditing(false)}></div>
          <div className="bg-cream rounded-[48px] border-4 border-charcoal p-8 w-full max-w-lg relative z-10 shadow-[12px_12px_0px_0px_#3A322B]">
            <div className="flex justify-between items-center mb-8">
              <h2 className="font-display text-3xl font-black">Edit Profile</h2>
              <button onClick={() => setIsEditing(false)} className="w-12 h-12 bg-white border-4 border-charcoal rounded-2xl flex items-center justify-center btn-pop">
                <iconify-icon icon="ph:x-bold" class="text-xl"></iconify-icon>
              </button>
            </div>
            
            {profileStatus && (
              <div
                role={profileStatus.type === 'error' ? 'alert' : 'status'}
                className={`mb-4 rounded-xl border-2 p-3 text-sm font-bold ${
                  profileStatus.type === 'error'
                    ? 'bg-red-100 border-red-500 text-red-700'
                    : 'bg-green-100 border-green-600 text-green-800'
                }`}
              >
                {profileStatus.text}
              </div>
            )}

            <form onSubmit={handleUpdateProfile} noValidate className="space-y-6">
              <div>
                <label htmlFor="profile-phone" className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Phone Number</label>
                <input
                  id="profile-phone"
                  type="text"
                  value={editForm.phone}
                  onChange={(e) => {
                    setEditForm({ ...editForm, phone: e.target.value });
                    if (profileErrors.phone) setProfileErrors((p) => ({ ...p, phone: '' }));
                  }}
                  aria-invalid={Boolean(profileErrors.phone)}
                  className={`w-full px-6 py-4 rounded-2xl border-3 bg-white font-bold ${profileErrors.phone ? 'border-red-500' : 'border-charcoal'}`}
                  placeholder="+91 98765 43210"
                />
                {profileErrors.phone && <p role="alert" className="mt-2 text-xs font-bold text-red-600">{profileErrors.phone}</p>}
              </div>
              <div>
                <label htmlFor="profile-address" className="block text-xs font-black uppercase tracking-widest mb-2 opacity-50">Delivery Address</label>
                <textarea
                  id="profile-address"
                  value={editForm.address}
                  onChange={(e) => {
                    setEditForm({ ...editForm, address: e.target.value });
                    if (profileErrors.address) setProfileErrors((p) => ({ ...p, address: '' }));
                  }}
                  aria-invalid={Boolean(profileErrors.address)}
                  className={`w-full px-6 py-4 rounded-2xl border-3 bg-white font-bold h-32 resize-none ${profileErrors.address ? 'border-red-500' : 'border-charcoal'}`}
                  placeholder="123 Adventure Lane&#10;Playville, 560001"
                ></textarea>
                {profileErrors.address && <p role="alert" className="mt-2 text-xs font-bold text-red-600">{profileErrors.address}</p>}
              </div>
              <button
                type="submit"
                disabled={savingProfile}
                className="w-full min-h-[48px] btn-pop bg-orange text-white border-4 border-charcoal py-4 rounded-2xl font-black text-lg uppercase tracking-wider disabled:opacity-50"
              >
                {savingProfile ? 'Saving...' : 'Save Changes'}
              </button>
            </form>
          </div>
        </div>
      )}
    </>
  );
}
