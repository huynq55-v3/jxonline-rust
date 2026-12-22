IncludeLib("FILESYS")
Include("\\script\\vng_event\\traogiai\\npah\\vng_awardclass.lua")
Include("\\script\\vng_event\\traogiai\\npah\\vng_toolaward.lua")
Include("\\script\\vng_event\\traogiai\\npah\\awards\\11\\awardlist.lua")
tbCurSeason = tbAwardClass:New()
tbCurSeason.nStartDate = 201210180000
tbCurSeason.nEndDate = 201210312400
tbCurSeason.strName = "Nhận thưởng Tiềm Long Nhất Hội"
tbCurSeason.strNPC = "Chiến Tâm Tôn Giả"
tbCurSeason.nID = 11
tbCurSeason.nFreeCellRequire  = 60
tbCurSeason.tbAccList = tbAwardList
tbCurSeason.tbPrizeList = {	
	[1] = {szName="Vòng Hào Quang Tiềm Long Nhất Hội",nTittleID=3004,nExpiredTime=259200},
	[2] = {szName="Phi phong cấp 6 lễ hộp",tbProp={6,1,30302,1,0,0},nCount=1,nExpiredTime=7*60*24},
	[3] = {szName="Phong Vân Bạch Mã",tbProp={0,10,19,1,0,0},nCount=1},
	[4] = {szName="Đồ Phổ Bạch Hổ Y",tbProp={6,1,3174,1,0,0},nCount=1},
	[5] = {szName="Hỗn Nguyên Chân Đơn",tbProp={6,1,30301,1,0,0},nCount=1},
	[6] = {szName="Hộ Mạch Đơn",tbProp={6,1,3203,1,0,0},nCount=1},
	[7] = {szName="Phiên Vũ ",tbProp={0,10,7,1,0,0},nCount=1},
	[8] = {szName="Hoàng kim ấn cấp 8 lễ hộp",tbProp={6,1,30303,1,0,0},nCount=1,nExpiredTime=7*60*24},
	[9] =  {szName="Càn Khôn Song Tuyệt Bội",tbProp={6,1,2219,1,0,0},nCount=1,nExpiredTime=129600},
	[10] = {szName="Đồ Phổ Bạch Hổ Khí Giới",tbProp={6,1,3182,1,0,0},nCount=1},
	[11] = {szName="Bạch Hổ Lệnh",tbProp={6,1,2357,1,0,0},nCount=1},
	[12] = {szName="Mặt nạ Vương Giả",tbProp={0,11,561,1,0,0},nCount=1,nExpiredTime=129600},
}
tbCurSeason.tbExtPointBit = {
	[1] = {nExtPoint = 5, nBit = 12},	
}
tbCurSeason.tbLog = {"TraoGiaiTiemLongNhatHoi", "NhanThuongTaiChienTamTonGia"}
if tbCurSeason:IsOver() == 1 then
	tbCurSeason = nil
else
	tbVngToolAward:AddSeason(tbCurSeason)
end
