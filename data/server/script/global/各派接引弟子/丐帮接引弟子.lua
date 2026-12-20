-- Sứ giả môn phái Cái Bang (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "丐帮",
	name = "Cái Bang",
	speaker = "Cái Bang Đệ Tử",
	series = 3,
	req_sex = nil,
	camp = 1,
	rank = 37,
	skills = {122, 119, 116},
	intro = "Thiên hạ đệ nhất bang chính là Cái Bang ta! Tuy ăn mặc rách rưới nhưng đệ tử rải khắp giang hồ, nghĩa khí ngất trời!",
	prompt = "Thiếu hiệp có muốn cùng huynh đệ Cái Bang uống rượu tiêu sầu, luyện Giáng Long Chưởng và Đả Cẩu Bổng không?",
	reactions = {
		["天忍教"] = "Bọn Thiên Nhẫn chuyên ức hiếp bá tánh, Cái Bang ta thấy một tên đánh một tên!",
		["少林派"] = "Chư vị đại sư Thiếu Lâm từ bi độ thế, đệ tử Cái Bang xin kính trọng.",
		["唐门"] = "Người Đường Môn tính tình cổ quái nhưng cũng có khí khái riêng.",
	},
}

function default_talk()
	jx_sect_talk(SECT)
end

function select()
	jx_sect_select(SECT)
end

function yes()
	jx_sect_yes(SECT)
end

function go()
	jx_sect_go(SECT)
end

function no()
	jx_sect_no(SECT)
end
