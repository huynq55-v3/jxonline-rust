-- Sứ giả môn phái Thiên Vương Bang (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "天王帮",
	name = "Thiên Vương Bang",
	speaker = "Thiên Vương Tướng Lĩnh",
	series = 0,
	req_sex = 0,
	camp = 3,
	rank = 43,
	skills = {34, 30, 29},
	intro = "Thiên Vương Bang ta khởi nghĩa nơi hồ Động Đình, lấy trượng nghĩa cứu dân làm trọng, thương pháp và chùy pháp vang danh thiên hạ!",
	prompt = "Nam tử hán đứng giữa đất trời, ngươi có nguyện gia nhập Thiên Vương Bang kề vai sát cánh cùng huynh đệ không?",
	reactions = {
		["少林派"] = "Thiên Vương Bang ta luôn kính trọng chư vị cao tăng Thiếu Lâm!",
		["峨嵋派"] = "Nữ hiệp Nga Mi từ bi bác ái, huynh đệ Thiên Vương xin bái phục!",
		["武当派"] = "Võ Đang đạo trưởng uy danh lẫy lừng, có dịp xin được thỉnh giáo!",
		["天忍教"] = "Kẻ của Thiên Nhẫn giáo đừng hòng dò la tin tức ở đây!",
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
