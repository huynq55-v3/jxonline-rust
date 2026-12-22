-- Helper dùng chung: hoàn thành nhiệm vụ nhập môn Lv.10 tại sư môn -> chính thức nhập phái & học chiêu nhập môn (UTF-8)

local JX_ENTRY_SECTS = {
	shaolin  = { name = "Thiếu Lâm",        series = 0, req_sex = 0,   camp = 1, rank = 1,  task = 7,  rev = {103, 19}, skills = {14, 10} },
	tianwang = { name = "Thiên Vương Bang", series = 0, req_sex = 0,   camp = 3, rank = 43, task = 3,  rev = {59, 21},  skills = {34, 30, 29} },
	tangmen  = { name = "Đường Môn",        series = 1, req_sex = nil, camp = 3, rank = 25, task = 2,  rev = {25, 15},  skills = {45} },
	wudu     = { name = "Ngũ Độc Giáo",     series = 1, req_sex = nil, camp = 2, rank = 49, task = 10, rev = {183, 70}, skills = {63, 65} },
	emei     = { name = "Nga Mi",           series = 2, req_sex = 1,   camp = 1, rank = 13, task = 1,  rev = {13, 9},   skills = {85, 80} },
	cuiyan   = { name = "Thúy Yên Môn",     series = 2, req_sex = 1,   camp = 3, rank = 31, task = 6,  rev = {154, 61}, skills = {99, 102} },
	gaibang  = { name = "Cái Bang",         series = 3, req_sex = nil, camp = 1, rank = 37, task = 8,  rev = {115, 40}, skills = {122, 119} },
	tianren  = { name = "Thiên Nhẫn Giáo",  series = 3, req_sex = nil, camp = 2, rank = 55, task = 4,  rev = {49, 28},  skills = {135, 145} },
	wudang   = { name = "Võ Đang",          series = 4, req_sex = nil, camp = 1, rank = 7,  task = 5,  rev = {81, 31},  skills = {153, 155} },
	kunlun   = { name = "Côn Lôn",          series = 4, req_sex = nil, camp = 3, rank = 19, task = 9,  rev = {131, 57}, skills = {169, 179} },
}

function jx_complete_entry_quest(fac_id)
	local sect = JX_ENTRY_SECTS[fac_id]
	if not sect then return end
	if GetFaction() ~= "" then return end
	if GetLevel() < 10 then return end
	if GetSeries() ~= sect.series then return end
	if sect.req_sex ~= nil and GetSex() ~= sect.req_sex then return end

	SetFaction(fac_id)
	SetCamp(sect.camp)
	SetCurCamp(sect.camp)
	SetRank(sect.rank)
	local u1000 = GetTask(1000)
	if u1000 == 240 or u1000 == 250 then
		SetTask(1000, 260)
		SyncTaskValue(1000)
	end
	if sect.rev then
		SetRevPos(sect.rev[1], sect.rev[2])
	end
	if GetTask(sect.task) < 10 * 256 then
		SetTask(sect.task, 10 * 256)
	end
	for i = 1, #sect.skills do
		local sid = sect.skills[i]
		if HaveMagic(sid) < 0 then
			AddMagic(sid, 0)
		end
	end
	Msg2Player("Chúc mừng ngươi đã hoàn thành nhiệm vụ nhập môn, chính thức gia nhập " .. sect.name .. " và lĩnh hội võ công nhập môn!")
end
