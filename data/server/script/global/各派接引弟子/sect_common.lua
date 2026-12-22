-- Khuôn mẫu dùng chung cho 10 Sứ giả môn phái tại cả 5 Tân Thủ Thôn (UTF-8)
-- Chuẩn VLTK: đạt cấp 10 nhập phái ngay tại Tân Thủ Thôn (đổi màu tên theo phe, học chiêu nhập môn,
-- mở mốc nhiệm vụ cấp 10 = 10*256), sau đó chọn đưa về Tổng đàn sư môn để làm chuỗi nhiệm vụ 10x–60x.

local SERIES_NAMES = {
	[0] = "Kim",
	[1] = "Mộc",
	[2] = "Thủy",
	[3] = "Hỏa",
	[4] = "Thổ",
}

local FACTION_ALIAS_TO_ID = {
	shaolin = "shaolin",
	["少林派"] = "shaolin",
	tianwang = "tianwang",
	["天王帮"] = "tianwang",
	tangmen = "tangmen",
	["唐门"] = "tangmen",
	wudu = "wudu",
	["五毒教"] = "wudu",
	emei = "emei",
	["峨嵋派"] = "emei",
	cuiyan = "cuiyan",
	["翠烟门"] = "cuiyan",
	gaibang = "gaibang",
	["丐帮"] = "gaibang",
	tianren = "tianren",
	["天忍教"] = "tianren",
	wudang = "wudang",
	["武当派"] = "wudang",
	kunlun = "kunlun",
	["昆仑派"] = "kunlun",
}

local FACTION_VN_NAMES = {
	shaolin = "Thiếu Lâm",
	tianwang = "Thiên Vương Bang",
	tangmen = "Đường Môn",
	wudu = "Ngũ Độc Giáo",
	emei = "Nga Mi",
	cuiyan = "Thúy Yên Môn",
	gaibang = "Cái Bang",
	tianren = "Thiên Nhẫn Giáo",
	wudang = "Võ Đang",
	kunlun = "Côn Lôn",
}

-- Thông số chuẩn server1 cho từng môn phái (mốc task 10*256, tọa độ Tổng đàn, chiêu nhập môn Lv.10)
local SECT_META = {
	shaolin  = { camp = 1, rank = 1,  task = 7,  rev = {103, 19}, w = 103, x = 1845, y = 2983, skills = {14, 10},     hint = "Về Thiếu Lâm làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	tianwang = { camp = 3, rank = 43, task = 3,  rev = {59, 21},  w = 59,  x = 1552, y = 3188, skills = {34, 30, 29}, hint = "Về Thiên Vương Đảo làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	tangmen  = { camp = 3, rank = 25, task = 2,  rev = {25, 15},  w = 25,  x = 3982, y = 5235, skills = {45},         hint = "Về Đường Môn làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	wudu     = { camp = 2, rank = 49, task = 10, rev = {183, 70}, w = 183, x = 1746, y = 2673, skills = {63, 65},     hint = "Về Ngũ Độc Giáo (Xích Hạt Trại) làm nhiệm vụ môn phái cấp 10 để học thêm võ công." },
	emei     = { camp = 1, rank = 13, task = 1,  rev = {13, 9},   w = 13,  x = 1898, y = 4978, skills = {85, 80},     hint = "Về Nga Mi Sơn làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	cuiyan   = { camp = 3, rank = 31, task = 6,  rev = {154, 61}, w = 154, x = 403,  y = 1361, skills = {99, 102},    hint = "Về Thúy Yên Môn làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	gaibang  = { camp = 1, rank = 37, task = 8,  rev = {115, 40}, w = 115, x = 1501, y = 3672, skills = {122, 119},   hint = "Về Tổng đàn Cái Bang làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	tianren  = { camp = 2, rank = 55, task = 4,  rev = {49, 28},  w = 49,  x = 1644, y = 3215, skills = {135, 145},   hint = "Về Thiên Nhẫn Giáo làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	wudang   = { camp = 1, rank = 7,  task = 5,  rev = {81, 31},  w = 81,  x = 1574, y = 3224, skills = {153, 155},   hint = "Về Võ Đang Sơn làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
	kunlun   = { camp = 3, rank = 19, task = 9,  rev = {131, 57}, w = 131, x = 1582, y = 3175, skills = {169, 179},   hint = "Về Côn Lôn Sơn làm nhiệm vụ môn phái cấp 10–60 để học thêm võ công." },
}

local function normalize_faction(raw)
	if not raw or raw == "" then
		return ""
	end
	return FACTION_ALIAS_TO_ID[raw] or raw
end

function jx_sect_uworld1000_done()
	SetTask(1000, 260)
	SyncTaskValue(1000)
	Msg2Player("Đệ tử tiếp dẫn môn phái bảo bạn đã là đệ tử của môn phái, có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end

function jx_sect_talk(sect)
	local fac = normalize_faction(GetFaction())
	local sect_key = normalize_faction(sect.id)
	if fac ~= "" then
		if fac == sect_key then
			local u1000 = GetTask(1000)
			if u1000 == 240 or u1000 == 250 then
				SetTask(1000, 250)
				SyncTaskValue(1000)
				Talk(1, "jx_sect_uworld1000_done", sect.speaker .. ": Ngươi đã là đệ tử của bổn phái, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
				return
			end
			Say(
				sect.speaker .. ": Đồng môn " .. sect.name .. ", ngươi có muốn ta đưa về Tổng đàn sư môn làm nhiệm vụ môn phái không?",
				2,
				"Xin đưa tại hạ về Tổng đàn!/go",
				"Ta còn việc bận ở đây/no"
			)
			return
		end
		local custom = sect.reactions and (sect.reactions[fac] or sect.reactions[sect.id])
		if custom then
			Say(sect.speaker .. ": " .. custom, 0)
		else
			local other = FACTION_VN_NAMES[fac] or fac
			Say(sect.speaker .. ": Thì ra là đệ tử của quý phái " .. other .. ", không biết có điều gì chỉ giáo?", 0)
		end
		return
	end

	if GetSeries() ~= sect.series then
		local sname = SERIES_NAMES[sect.series] or "bổn hệ"
		Say(sect.speaker .. ": Bản phái thuộc ngũ hành hệ " .. sname .. ", không hợp với căn cơ của ngươi, xin hãy tìm môn phái khác!", 0)
		return
	end

	if sect.req_sex ~= nil and GetSex() ~= sect.req_sex then
		if sect.req_sex == 0 then
			Say(sect.speaker .. ": Bản phái chỉ thu nhận nam đệ tử, nữ hiệp xin hãy chọn môn phái khác!", 0)
		else
			Say(sect.speaker .. ": Bản phái chỉ thu nhận nữ đệ tử, thiếu hiệp xin hãy chọn môn phái khác!", 0)
		end
		return
	end

	Talk(1, "select", sect.speaker .. ": " .. sect.intro)
end

function jx_sect_select(sect)
	Say(
		sect.speaker .. ": " .. sect.prompt,
		2,
		"Gia nhập " .. sect.name .. "/yes",
		"Để ta suy nghĩ thêm/no"
	)
end

function jx_sect_yes(sect)
	if normalize_faction(GetFaction()) ~= "" then
		return
	end
	if GetSeries() ~= sect.series or (sect.req_sex ~= nil and GetSex() ~= sect.req_sex) then
		return
	end
	if GetLevel() < 10 then
		Say(sect.speaker .. ": Tu vi của ngươi vẫn chưa đủ cấp 10, hãy ra ngoài thành rèn luyện thêm rồi quay lại!", 0)
		return
	end
	Say(
		sect.speaker .. ": Ngươi đã đạt cấp 10, tư chất xuất chúng! Ngươi có chắc muốn bái nhập " .. sect.name .. " không?",
		2,
		"Bái nhập môn phái/go",
		"Khoan đã/no"
	)
end

function jx_sect_go(sect)
	local fac = normalize_faction(GetFaction())
	local sect_key = normalize_faction(sect.id)
	local meta = SECT_META[sect_key]
	if not meta then
		return
	end

	-- Đã là đệ tử bổn phái: đưa về Tổng đàn sư môn
	if fac == sect_key then
		NewWorld(meta.w, meta.x, meta.y)
		SetFightState(0)
		Msg2Player("Đã đưa ngươi trở về Tổng đàn " .. sect.name .. ". " .. meta.hint)
		return
	end

	-- Tân thủ đủ cấp 10: nhập phái ngay tại thôn + học chiêu nhập môn + mở mốc nhiệm vụ cấp 10 (10*256)
	if fac ~= "" or GetLevel() < 10 then
		return
	end
	if GetSeries() ~= sect.series or (sect.req_sex ~= nil and GetSex() ~= sect.req_sex) then
		return
	end
	SetFaction(sect_key)
	SetCamp(meta.camp)
	SetCurCamp(meta.camp)
	SetRank(meta.rank)
	SetRevPos(meta.rev[1], meta.rev[2])
	local u1000 = GetTask(1000)
	if u1000 == 240 or u1000 == 250 then
		SetTask(1000, 260)
		SyncTaskValue(1000)
	end
	if GetTask(meta.task) < 10 * 256 then
		SetTask(meta.task, 10 * 256)
	end
	for i = 1, #meta.skills do
		local sid = meta.skills[i]
		if HaveMagic(sid) < 0 then
			AddMagic(sid, 0)
		end
	end
	Msg2Player("Chúc mừng ngươi đã gia nhập " .. sect.name .. " và lĩnh hội võ công nhập môn!")
	Say(
		sect.speaker .. ": Hoan nghênh ngươi chính thức trở thành đệ tử " .. sect.name .. "! Hãy về Tổng đàn sư môn làm nhiệm vụ môn phái cấp 10–60 để học thêm tuyệt kỹ bổn môn.",
		2,
		"Đưa ta về Tổng đàn sư môn ngay!/go",
		"Để ta ở lại thôn thêm chút nữa/no"
	)
end

function jx_sect_no(sect)
	Say(sect.speaker .. ": Khi nào suy nghĩ thông suốt hãy quay lại tìm ta!", 0)
end
