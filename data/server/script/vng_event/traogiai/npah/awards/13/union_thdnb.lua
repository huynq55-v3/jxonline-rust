IncludeLib("FILESYS")
Include("\\script\\vng_event\\traogiai\\npah\\vng_awardclass.lua")
Include("\\script\\vng_event\\traogiai\\npah\\vng_toolaward.lua")
Include("\\script\\vng_event\\traogiai\\npah\\awards\\13\\awardlist.lua")
tbCurSeason = tbAwardClass:New()
tbCurSeason.nStartDate = 201012010000
tbCurSeason.nEndDate = 201212062400
tbCurSeason.strName = "Trao giải UNION và bốc thăm THDNB"
tbCurSeason.strNPC = "Chiến Tâm Tôn Giả"
tbCurSeason.nID = 13
tbCurSeason.nFreeCellRequire  = 60
tbCurSeason.tbAccList = tbAwardList
tbCurSeason.tbPrizeList = {	
	[1] = {szName="Mặt nạ - Anh hùng chiến trường",tbProp={0,11,482,1,0,0},nCount=1,nExpiredTime=10080,nUsageTime=60},
	[2] = {szName="Mặt nạ - Anh hùng chiến trường",tbProp={0,11,482,1,0,0},nCount=1,nExpiredTime=259200},
	[3] = {szName="Xích Long Câu",tbProp={0,10,9,1,0,0},nCount=1},
	[4] = {szName="Huyết Long Đằng Cấp 6",tbProp={6,1,30289,6,0,0},nCount=1},
	[5] = {szName="Túi Thiên Lộc Phúc",tbProp={6,1,3268,1,0,0},nCount=1,nExpiredTime=20160},
	[6] = {szName = "Điểm Kinh Nghiệm", nExp=100000000},
	[7] = {szName = "Điểm Kinh Nghiệm", nExp=150000000},
	[8] = {szName="Chân Nguyên Đơn (đại)",tbProp={6,1,30229,1,0,0},nCount=1,nBindState=-2},
	[9] = {szName="Hộ Mạch Đơn",tbProp={6,1,3203,1,0,0},nCount=1},
	[10] = {szName="Bạch Hổ Khí Giới - Tự chọn hệ phái",tbProp={6,1,30242,1,0,0},nCount=3,tbParam={7,0,0,0,0,0}},
	[11] = {szName="Tứ Hải Tiêu Diêu Đơn Lễ Hộp",tbProp={6,1,2398,1,0,0},nCount=1,nExpiredTime=20160},
	[12] = {szName="Viêm Đế Lệnh",tbProp={6,1,1617,1,0,0},nCount=1,nExpiredTime=20160},
	[13] = {szName="Long Huyết Hoàn",tbProp={6,1,2117,1,0,0},nCount=1,nExpiredTime=20160},
	[14] = {szName="Ngọc Trùng Luyện Lễ Hộp",tbProp={6,1,30323,1,0,0},nCount=1,nExpiredTime=10080,nBindState=-2},
	[15] = {szName="Túi Quà Sự Kiện",tbProp={6,1,30324,1,0,0},nCount=1,nExpiredTime=10080,nBindState=-2},
}
tbCurSeason.tbExtPointBit = {
	[1] = {nExtPoint = 5, nBit = 13},	
}
tbCurSeason.tbLog = {"UNION_THDNB", "NhanThuongTaiChienTamTonGia"}
if tbCurSeason:IsOver() == 1 then
	tbCurSeason = nil
else
	tbVngToolAward:AddSeason(tbCurSeason)
end
