-- Kiriman otomatis TikTok atas nama toko sempat tercatat sebagai tulisan admin, sehingga chatnya tampak sudah dijawab dan AI ikut diam.
update shop_messages m set by = 'system' from shop_chats c where c.id = m.chat_id and c.channel = 'tiktok' and m.by = 'admin' and m.kind = 'other';
update shop_chats c set last_by = m.by, snippet = left(regexp_replace(m.text, '\s+', ' ', 'g'), 140), last_at = m.at,
    paused_until = case when exists (select 1 from shop_messages a where a.chat_id = c.id and a.by = 'admin' and a.at > now() - interval '1 hour') then c.paused_until end,
    last_remote = '' -- percakapannya diambil ulang lebih dalam sekali
from shop_chats k cross join lateral (select by, text, at from shop_messages where chat_id = k.id order by by = 'system', at desc, id desc limit 1) m
where k.id = c.id and c.channel = 'tiktok';
update ai_notes set body = replace(body, 'sebelum masa garansi Shopee habis', 'sebelum masa garansi di aplikasi habis') where topic = 'Batal, tukar, dan garansi';
