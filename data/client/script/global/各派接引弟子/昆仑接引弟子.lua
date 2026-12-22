-- Sứ giả môn phái Côn Lôn (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "昆仑派",
	name = "Côn Lôn",
	speaker = "Côn Lôn Hộ Pháp",
	series = 4,
	req_sex = nil,
	camp = 3,
	rank = 75,
	skills = {169, 179, 167},
	intro = "Côn Lôn phái ta tọa lạc nơi Tây Vực hùng vĩ, sở trường ngự phong lôi pháp, một khi xuất chiêu sấm sét vang trời!",
	prompt = "Ngươi có muốn theo ta lên núi Côn Lôn, học Hô Phong Pháp và Cuồng Lôi Chấn Địa không?",
	reactions = {
		["武当派"] = "Kiếm pháp Võ Đang trầm ổn, nhưng lôi pháp Côn Lôn ta cũng chẳng kém cạnh đâu.",
		["天忍教"] = "Nếu không có việc gì hệ trọng thì mau tránh sang một bên!",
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
