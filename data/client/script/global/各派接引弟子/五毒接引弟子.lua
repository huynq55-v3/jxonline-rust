-- Sứ giả môn phái Ngũ Độc Giáo (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "五毒教",
	name = "Ngũ Độc Giáo",
	speaker = "Ngũ Độc Tán Nhân",
	series = 1,
	req_sex = nil,
	camp = 2,
	rank = 49,
	skills = {63, 65, 62},
	intro = "Ngũ Độc Giáo ta tinh thông cổ thuật và độc chưởng, trên giang hồ nghe tên ai cũng phải kiêng dè ba phần!",
	prompt = "Muốn nếm thử uy lực Độc Sa Chưởng và Huyết Thủ Độc Sát của Ngũ Độc Giáo không? Hãy gia nhập bản giáo!",
	reactions = {
		["唐门"] = "Ám khí Đường Môn rất nhanh, nhưng độc cổ Ngũ Độc cũng chẳng dễ đối phó đâu.",
		["少林派"] = "Đám hòa thượng Thiếu Lâm luôn miệng nhân nghĩa, gặp ta tránh xa một chút.",
		["武当派"] = "Đạo sĩ Võ Đang bớt nói lời thanh cao đi, bản giáo không ưa đâu!",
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
