-- Sứ giả môn phái Đường Môn (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "唐门",
	name = "Đường Môn",
	speaker = "Đường Môn Thị Vệ",
	series = 1,
	req_sex = nil,
	camp = 3,
	rank = 25,
	skills = {45, 43},
	intro = "Đường Môn ở đất Thục nổi tiếng thiên hạ về ám khí và cơ quan bẫy rập, hành sự không câu nệ giáo điều chính tà.",
	prompt = "Ngươi có dám bước vào Đường Môn học Tịch Lịch Đạn và tuyệt kỹ ám khí độc môn không?",
	reactions = {
		["峨嵋派"] = "Quý phái và bản môn tuy cùng ở đất Thục nhưng xưa nay ít qua lại.",
		["翠烟门"] = "Đường Môn ta tuy không câu nệ lễ giáo nhưng cũng không bắt nạt nữ nhi.",
		["五毒教"] = "Ngũ Độc dùng độc xảo quyệt, nhưng trước ám khí Đường Môn cũng chưa chắc chiếm thế thượng phong.",
		["天忍教"] = "Ngươi và ta không phải bạn cũng chẳng phải thù, không cần khách sáo.",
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
