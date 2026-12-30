-- Balasan admin dicatat ChatGerCep dua kali: sebagai admin, lalu sebagai AI saat benar-benar terkirim. Yang sudah tersalin digabung di sini,
-- yang baru digabung src/chat.rs (merge_echoes).
with pairs as (
    select a.id as keep, m.id as gone, m.at from chat_messages a
    cross join lateral (select id, at from chat_messages m where m.chat_id = a.chat_id and m.by = 'admin' and m.id < a.id and m.text = a.text and a.at - m.at between interval '0' and interval '10 minutes' order by m.id desc limit 1) m
    where a.by = 'ai'
), gone as (delete from chat_messages where id in (select gone from pairs))
update chat_messages c set by = 'admin', at = pairs.at from pairs where c.id = pairs.keep;
update chats c set last_by = m.by from (select distinct on (chat_id) chat_id, by from chat_messages order by chat_id, id desc) m where m.chat_id = c.id and m.by <> c.last_by;
