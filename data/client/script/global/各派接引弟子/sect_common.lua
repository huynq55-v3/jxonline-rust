-- Khuôn mẫu dùng chung cho 10 Sứ giả môn phái tại cả 5 Tân Thủ Thôn (UTF-8)

local SERIES_NAMES = {
	[0] = "Kim",
	[1] = "Mộc",
	[2] = "Thủy",
	[3] = "Hỏa",
	[4] = "Thổ",
}

local FACTION_ALIAS_TO_ID = {
	shaolin = "少林派",
	["少林派"] = "少林派",
	tianwang = "天王帮",
	["天王帮"] = "天王帮",
	tangmen = "唐门",
	["唐门"] = "唐门",
	wudu = "五毒教",
	["五毒教"] = "五毒教",
	emei = "峨嵋派",
	["峨嵋派"] = "峨嵋派",
	cuiyan = "翠烟门",
	["翠烟门"] = "翠烟门",
	gaibang = "丐帮",
	["丐帮"] = "丐帮",
	tianren = "天忍教",
	["天忍教"] = "天忍教",
	wudang = "武当派",
	["武当派"] = "武当派",
	kunlun = "昆仑派",
	["昆仑派"] = "昆仑派",
}

local FACTION_VN_NAMES = {
	["少林派"] = "Thiếu Lâm",
	["天王帮"] = "Thiên Vương Bang",
	["唐门"] = "Đường Môn",
	["五毒教"] = "Ngũ Độc Giáo",
	["峨嵋派"] = "Nga Mi",
	["翠烟门"] = "Thúy Yên Môn",
	["丐帮"] = "Cái Bang",
	["天忍教"] = "Thiên Nhẫn Giáo",
	["武当派"] = "Võ Đang",
	["昆仑派"] = "Côn Lôn",
}

local function normalize_faction(raw)
	if not raw or raw == "" then
		return ""
	end
	return FACTION_ALIAS_TO_ID[raw] or raw
end

function jx_sect_talk(sect)
	local fac = normalize_faction(GetFaction())
	if fac ~= "" then
		if fac == sect.id then
			Say(sect.speaker .. ": Lâu ngày không gặp đồng môn " .. sect.name .. ", dạo này võ công của ngươi đã tinh tiến thêm nhiều chưa?", 0)
			return
		end
		local custom = sect.reactions and sect.reactions[fac]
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
	if GetFaction() ~= "" then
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
	if GetFaction() ~= "" or GetLevel() < 10 then
		return
	end
	if GetSeries() ~= sect.series or (sect.req_sex ~= nil and GetSex() ~= sect.req_sex) then
		return
	end
	SetFaction(sect.id)
	SetCamp(sect.camp)
	SetCurCamp(sect.camp)
	SetRank(sect.rank)
	for i = 1, #sect.skills do
		AddMagic(sect.skills[i], 0)
	end
	Msg2Player("Chúc mừng ngươi đã gia nhập " .. sect.name .. " và lĩnh hội võ công nhập môn!")
	Say(sect.speaker .. ": Hoan nghênh ngươi chính thức trở thành đệ tử " .. sect.name .. "! Hãy mở bảng Võ Công (F5) để xem và nâng cấp chiêu thức nhập môn.", 0)
end

function jx_sect_no(sect)
	Say(sect.speaker .. ": Khi nào suy nghĩ thông suốt hãy quay lại tìm ta!", 0)
end
