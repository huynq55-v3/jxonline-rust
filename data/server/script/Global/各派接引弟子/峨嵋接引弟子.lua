-- Sứ giả môn phái Nga Mi (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "峨嵋派",
	name = "Nga Mi",
	speaker = "Nga Mi Cẩm Y Ni",
	series = 2,
	req_sex = 1,
	camp = 1,
	rank = 13,
	skills = {85, 80, 77},
	intro = "Nga Mi phái ta do nữ hiệp sáng lập, kiếm pháp thanh thoát uyển chuyển lại có từ bi tâm pháp cứu trợ đồng đội.",
	prompt = "Vị cô nương này băng thanh ngọc khiết, có nguyện bái nhập Nga Mi phái tu luyện kiếm pháp và chưởng pháp không?",
	reactions = {
		["翠烟门"] = "Hai phái nữ hiệp ta đều xuất thân thanh khiết, hãy cùng hành tẩu giúp đời.",
		["武当派"] = "Võ Đang và Nga Mi cùng thuộc chính đạo, gặp nhau tất phải tương trợ.",
		["天忍教"] = "Đệ tử Thiên Nhẫn nếu không làm điều ác, Nga Mi ta cũng không làm khó.",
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
