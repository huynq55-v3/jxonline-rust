-- Sứ giả môn phái Thiên Nhẫn Giáo (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "天忍教",
	name = "Thiên Nhẫn Giáo",
	speaker = "Thiên Nhẫn Tử Sĩ",
	series = 3,
	req_sex = nil,
	camp = 2,
	rank = 55,
	skills = {135, 145, 132},
	intro = "Thiên Nhẫn Giáo quy tụ cường giả muôn phương, hỏa công mãnh liệt như Tàn Dương Như Huyết và Đạn Chỉ Liệt Diễm đủ thiêu rụi mọi đối thủ!",
	prompt = "Nếu ngươi muốn nắm giữ sức mạnh tối thượng trên giang hồ, hãy bái nhập Thiên Nhẫn Giáo ngay hôm nay!",
	reactions = {
		["丐帮"] = "Lũ ăn mày Cái Bang chớ có cản đường đại sự của Thiên Nhẫn Giáo!",
		["天王帮"] = "Thiên Vương Bang là tử địch của bản giáo, bớt nhiều lời đi!",
		["武当派"] = "Đám đạo sĩ Võ Đang giả nhân giả nghĩa, sớm muộn gì cũng nếm mùi hỏa diễm!",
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
