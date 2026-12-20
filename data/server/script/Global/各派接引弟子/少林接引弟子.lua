-- Sứ giả môn phái Thiếu Lâm (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

Include("\\script\\global\\各派接引弟子\\sect_common.lua")

local SECT = {
	id = "少林派",
	name = "Thiếu Lâm",
	speaker = "Thiếu Lâm La Hán",
	series = 0,
	req_sex = 0,
	camp = 1,
	rank = 1,
	skills = {14, 10, 8},
	intro = "A Di Đà Phật! Thiếu Lâm là Thái Sơn Bắc Đẩu của võ lâm Trung Nguyên, bảy mươi hai tuyệt kỹ lấy từ bi và chính khí làm gốc.",
	prompt = "Thiếu hiệp căn cốt bất phàm, có muốn quy y cửa Phật, bái nhập Thiếu Lâm Tự học nghệ hành hiệp trượng nghĩa không?",
	reactions = {
		["天王帮"] = "A Di Đà Phật! Thiên Vương Bang và Thiếu Lâm cùng giữ đại nghĩa, thật đáng kính trọng!",
		["唐门"] = "A Di Đà Phật! Đệ tử Đường Môn hành sự phóng khoáng, nhưng vẫn cần giữ chừng mực thiện lương.",
		["五毒教"] = "A Di Đà Phật! Dùng độc hại người khó bền lâu, mong thí chủ sớm quay đầu hướng thiện.",
		["天忍教"] = "A Di Đà Phật! Thiện ác rạch ròi, thí chủ nên lấy hòa bình làm trọng.",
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
