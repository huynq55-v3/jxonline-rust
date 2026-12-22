-- Sứ giả môn phái Thúy Yên Môn (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "翠烟门",
	name = "Thúy Yên Môn",
	speaker = "Thúy Yên Hoa Sứ",
	series = 2,
	req_sex = 1,
	camp = 3,
	rank = 67,
	skills = {99, 102, 95},
	intro = "Thúy Yên Môn ẩn mình nơi non xanh nước biếc vùng Vân Nam, chiêu thức tựa phong hoa tuyết nguyệt, mỹ lệ mà sắc bén vô cùng.",
	prompt = "Tỷ muội có muốn gia nhập Thúy Yên Môn, luyện Phong Hoa Tuyết Nguyệt và Phong Quyển Tàn Tuyết không?",
	reactions = {
		["峨嵋派"] = "Tỷ muội Nga Mi kiếm pháp thanh cao, hôm nào rảnh rỗi xin được luận bàn vài chiêu.",
		["唐门"] = "Người Đường Môn hành sự khó đoán, xin đừng chọc giận tỷ muội Thúy Yên.",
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
