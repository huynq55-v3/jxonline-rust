-- Sứ giả môn phái Võ Đang (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "武当派",
	name = "Võ Đang",
	speaker = "Võ Đang Đạo Nhân",
	series = 4,
	req_sex = nil,
	camp = 1,
	rank = 7,
	skills = {153, 155, 152},
	intro = "Vô lượng Thọ Phật! Võ Đang lấy tĩnh chế động, lấy nhu thắng cương, Thái Cực Thần Công và Nộ Lôi Chỉ danh chấn giang hồ.",
	prompt = "Đạo hữu có tâm hướng thiện và muốn lĩnh hội kiếm pháp huyền diệu của Võ Đang phái không?",
	reactions = {
		["峨嵋派"] = "Vô lượng Thọ Phật! Quý phái Nga Mi và Võ Đang vốn chung nguồn chính khí.",
		["天忍教"] = "Đạo bất đồng bất tương vi mưu, mong thí chủ đừng làm điều thương thiên hại lý.",
		["昆仑派"] = "Cùng thuộc chính thống đạo môn hệ Thổ, hôm nào xin được đàm đạo cùng đạo hữu Côn Lôn.",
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
