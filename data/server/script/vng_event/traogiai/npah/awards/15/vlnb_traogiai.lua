IncludeLib("FILESYS")
Include("\\script\\vng_event\\traogiai\\npah\\vng_awardclass.lua")
Include("\\script\\vng_event\\traogiai\\npah\\vng_toolaward.lua")
Include("\\script\\vng_event\\traogiai\\npah\\awards\\15\\awardlist.lua")
tbCurSeason = tbAwardClass:New()
tbCurSeason.nStartDate = 201004180000
tbCurSeason.nEndDate = 201304212400
tbCurSeason.strName = "Nhận thưởng Võ Lâm Ngũ Bá 2"
tbCurSeason.strNPC = "Chiến Tâm Tôn Giả"
tbCurSeason.nID = 15
tbCurSeason.nFreeCellRequire  = 30
tbCurSeason.tbAccList = tbAwardList
tbCurSeason.tbPrizeList = {	
	[1] = {szName="Bộ trang bị Bạch Hổ(Max Option) - Tự chọn hệ phái",tbProp={6,1,30242,1,0,0},nCount=1,tbParam={33,0,0,0,0,0}},
	[2] = {szName="Bộ trang bị Bạch Hổ - Tự chọn hệ phái",tbProp={6,1,30242,1,0,0},nCount=1,tbParam={11,0,0,0,0,0}},
	[3] = {szName="Phi phong cấp 6 lễ hộp",tbProp={6,1,30302,1,0,0},nCount=1,nExpiredTime=10080},
	[4] = {szName="Hồng bao An khang",tbProp={6,1,2105,1,0,0},nCount=1},
	[5] = {szName="Tử Kim Chân Đơn",tbProp={6,1,2263,1,0,0},nCount=1,tbParam={2000000000}},
	[6] = {szName="Mặt nạ - Anh hùng chiến trường",tbProp={0,11,482,1,0,0},nCount=1,nExpiredTime=43200},
	[7] = {szName="Bộ trang bị Xích Lân - Tự chọn hệ phái",tbProp={6,1,30386,1,0,0},nCount=1,nBindState=-2,tbParam={11,1,43200,0,0,0},nExpiredTime=10080},
}

tbCurSeason.tbExtPointBit = {
	[1] = {nExtPoint = 3, nBit = 9},	
}
tbCurSeason.tbLog = {"AWARD_VLNB2", "NhanThuongTaiChienTamTonGia"}
if tbCurSeason:IsOver() == 1 then
	tbCurSeason = nil
else
	tbVngToolAward:AddSeason(tbCurSeason)
end
