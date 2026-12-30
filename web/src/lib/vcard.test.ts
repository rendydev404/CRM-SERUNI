import { expect, test } from 'vitest'
import { readCards } from './vcard'

test('berkas kontak HP', () => {
  const vcf = ['BEGIN:VCARD', 'VERSION:3.0', 'N:Admin;Ninis;;;', 'FN:Ninis Admin', 'item1.TEL;TYPE=CELL:+62 812-0000-0001', 'TEL;TYPE=WORK:021 123', 'END:VCARD', 'BEGIN:VCARD', 'N;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:;=42=75=64=69 =F0=9F=98=', '=80;;;', 'TEL;CELL:081200000002', 'TEL;CELL:081200000003', 'END:VCARD', 'BEGIN:VCARD', 'FN:Toko Maju\\, Ja', ' ya', 'TEL:+62 812-0000-0001', 'TEL;VALUE=uri:tel:+6281200000004', 'END:VCARD'].join('\r\n')
  expect(readCards(vcf)).toEqual([
    { phone: '+62 812-0000-0001', name: 'Ninis Admin' },
    { phone: '081200000002', name: 'Budi 😀' },
    { phone: '081200000003', name: 'Budi 😀' },
    { phone: '+6281200000004', name: 'Toko Maju, Jaya' },
  ])
  expect(readCards('bukan berkas kontak')).toEqual([])
})
