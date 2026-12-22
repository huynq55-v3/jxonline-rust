IncludeLib("FILESYS")
Include("\\script\\vng_event\\traogiai\\npah\\vng_awardclass.lua")
Include("\\script\\vng_event\\traogiai\\npah\\vng_toolaward.lua")
Include("\\script\\vng_event\\traogiai\\npah\\awards\\14\\awardlist.lua")
tbCurSeason = tbAwardClass:New()
tbCurSeason.nStartDate = 201301170000
tbCurSeason.nEndDate = 201301232400
tbCurSeason.strName = "Nhận thưởng trao giải THDNB 12"
tbCurSeason.strNPC = "Chiến Tâm Tôn Giả"
tbCurSeason.nID = 14
tbCurSeason.nFreeCellRequire  = 60
tbCurSeason.tbAccList = tbAwardList
tbCurSeason.tbPrizeList = {	
	[1] = {szName="Mặt nạ - Anh hùng chiến trường",tbProp={0,11,482,1,0,0},nCount=1,nExpiredTime=259200},
	[2] = {szName="Hoàng chân đơn",tbProp={6,1,2264,6,0,0},nCount=1},
	[3] = {szName="Hỗn nguyên chân đơn",tbProp={6,1,30301,1,0,0},nCount=1},
	[4] = {szName="Phi phong Ngự Phong (Xác suất hóa giải sát thương)",tbProp={0,3474},nCount=1,nQuality = 1,nExpiredTime=259200},
	[5] = {szName="Nhất Kỷ Càn Khôn Phù", tbProp={6,1,2126,1,0,0}, nCount=1,nBindState=-2},	
	[6] = {szName="Bạch Hổ Trùng Luyện Ngọc",tbProp={6,1,3187,1,0,0},nCount=1,nBindState=-2},
	[7] = {szName="Tử Kim Chân Đơn",tbProp={6,1,2263,1,0,0},nCount=1,tbParam={2000000000},nBindState=-2},
	[8] = {szName="Huyền Chân Đơn",tbProp={6,1,1678,1,0,0},nCount=1,tbParam={1500000000},nBindState=-2},
	[9] = {szName="Càn Khôn Song Tuyệt Bội",tbProp={6,1,2219,1,0,0},nCount=1,nExpiredTime=43200},
	[10] = {szName="Hộ Mạch Đơn",tbProp={6,1,3203,1,0,0},nCount=1},
	[11] = {szName="Chân Nguyên Đơn (trung)",tbProp={6,1,30228,1,0,0},nCount=1,nBindState=-2},
	[12]={szName="Quả Hoàng Kim (100)",tbProp={6,1,30095,1,0,0},nCount=1},
	[13] = {szName="Phong Vân Bạch Mã",tbProp={0,10,19,1,0,0},nCount=1},
	[14] = {szName="Bộ trang bị Bạch Hổ - Tự chọn hệ phái",tbProp={6,1,30242,1,0,0},nCount=1,tbParam={11,0,0,0,0,0}},
	[15] = {szName="Mặt nạ - Anh hùng chiến trường Lễ Hộp",tbProp={6,1,30361,1,0,0},nCount=1,nExpiredTime=7*24*60},
	[16] = {szName="Bảo rương Hoàng Chân Đơn",tbProp={6,1,30362,1,0,0},nCount=1,nExpiredTime=7*24*60},
	[17] = {szName="Rương hỗn nguyên chân đơn",tbProp={6,1,30363,1,0,0},nCount=1,nExpiredTime=7*24*60},
}

tbCurSeason.tbExtPointBit = {
	[1] = {nExtPoint = 5, nBit = 10},	
}
tbCurSeason.tbLog = {"UNION_THDNB", "NhanThuongTaiChienTamTonGia"}
if tbCurSeason:IsOver() == 1 then
	tbCurSeason = nil
else
	tbVngToolAward:AddSeason(tbCurSeason)
end
