-- 炼金活动 Npc对话
Include("\\script\\event\\jiefang_jieri\\201004\\refining_iron\\head.lua")
Include("\\script\\task\\system\\task_string.lua");

-- Npc对话
function tbRefiningIron:NpcTalk()
	
	if tbRefiningIron:IsCarryOn() ~= 1 then
		return
	end
	
	local tbTaskSay = {"<dec><npc>Trong thời gian hoạt động, các vị đại hiệp có thể đến đây nâng cấp thép tinh luyện. Thép tinh luyện cấp thấp có thể thông qua các hoạt động phong lăng độ và áo chiến sĩ nhận được, hoặc có thể mua vật phẩm này tại Kỳ Trân Các. Ghép 2 thép cấp thấp có thể nhận được 1 thép tinh luyện cấp cao hơn",};
	
	for i = 2,9 do
		tinsert(tbTaskSay, format("Ta muốn luyện thép tinh luyện cấp %d/#tbRefiningIron:UpdataIron(%d)", i, i));
	end
	
	tinsert(tbTaskSay, "Hủy bỏ /Cancel");
	CreateTaskSay(tbTaskSay);
end

-- 升级铁
function tbRefiningIron:UpdataIron(nLevel)
	
	-- 未举行
	if tbRefiningIron:IsCarryOn() ~= 1 then
		return
	end
	
	-- Bug
	if nLevel <= 1 or nLevel > 10 then
		return
	end	
	
	-- 背包空间
	if CalcFreeItemCellCount() < 1 then
		CreateTaskSay({"Xin hãy sắp xếp lại hành trang!",  "Được rồi./Cancel",});
		return 
	end	
		
	-- 原料不足
	if CalcItemCount(3, 6, 1, 2293, nLevel - 1) < 2 then
		CreateTaskSay({format("<dec><npc>Xin hãy chuẩn bị 2 thép tinh luyện cấp %d!",nLevel - 1),  "Được rồi./Cancel",});
		return
	end
	
	-- 扣除失败
	if ConsumeItem(3, 2, 6, 1, 2293, nLevel - 1) ~= 1 then
		Msg2Player("Khấu trừ thép tinh luyện thất bại");
		return
	end
	
	-- 合成失败
	if random(1, 100) > self.tbUpdataRate[nLevel] then
		local tbAwardItem = 
		{
			szName="Thép Tinh Luyện", 
			tbProp={6,1, 2293, nLevel - 1,0,0},
			nCount = 1,
			nExpiredTime=self.nCloseDate,
		};
		tbAwardTemplet:GiveAwardByList(tbAwardItem, "Thép tinh luyện gộp thất bại, trả lại thép tinh luyện.");
		CreateTaskSay({"<dec><npc>Thật đáng tiếc, luyện thép đã thất bại! Ta nghĩ lần sau sẽ thành công đó!",  "Được rồi./Cancel",});
		return	
	end
	
	-- 合成成功
	local tbAwardItem = 
	{
		szName="Thép Tinh Luyện", 
		tbProp={6,1, 2293, nLevel,0,0},
		nCount = 1,
		nExpiredTime=self.nCloseDate,
	};
	tbAwardTemplet:GiveAwardByList(tbAwardItem, "Ghép thép tinh luyện");
	
	-- 高品质提示
	if nLevel >= 7 then
		local szmsg = format("Chúc mừng cao thủ %s đã nhận được thép tinh luyện cấp %d. Hi vọng ngươi sẽ có nhiều may mắn hơn nữa!", GetName(), nLevel);
		local _, nTongId = GetTongName(); 
		if nTongId ~= 0 then
			Msg2Tong(nTongId, szmsg);
		end
		Msg2SubWorld(szmsg);
	end
	
end