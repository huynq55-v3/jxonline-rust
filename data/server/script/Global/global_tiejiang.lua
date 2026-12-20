

Include("\\script\\global\\recoin_goldenequip.lua")
Include("\\script\\global\\equipenchase_help.lua") 
Include("\\script\\task\\newtask\\education\\jiaoyutasknpc.lua") 
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\global\\紫色及黄金装备铸造.lua")
Include("\\script\\global\\shenmi_chapman.lua");	--修装备功能
Include("\\script\\global\\equip_system.lua"); -- Tính năng: Chế tạo đồ tím và hkmp
Include("\\script\\activitysys\\npcdailog.lua")
Include("\\script\\misc\\eventsys\\type\\npc.lua")



--------固定对话 城市--------
function tiejiang_city(...)
	
	local nNpcIndex = GetLastDiagNpc();
	--local szNpcName = GetNpcName(nNpcIndex);
	--if NpcName2Replace then szNpcName = NpcName2Replace(szNpcName) end
	local szNpcName = "Thợ rèn trong thành"
	local tbDailog = DailogClass:new(szNpcName);
	G_ACTIVITY:OnMessage("ClickNpc", tbDailog, nNpcIndex);
	
	EventSys:GetType("AddNpcOption"):OnEvent(szNpcName, tbDailog, nNpcIndex)
	
	local aryParam = arg;
	
	if (getn(aryParam) == 0) then
		tbDailog.szTitleMsg = TIEJIANG_DIALOG
	else
		for i = 1, getn(aryParam) do
			if (i == 1) then
				tbDailog.szTitleMsg = TIEJIANG_DIALOG
			else
				local _,_, szOpt, szFun = strfind(aryParam[i], "([^/]+)/([^/]+)")
				local fn = getglobal(szFun)
				if fn then
					tbDailog:AddOptEntry(szOpt, fn);	
				end
			end;
		end;
	end;
	
	
	tbDailog.szTitleMsg = gsub(tbDailog.szTitleMsg, "<dec>", "")
	tbDailog:AddOptEntry("Giao dịch", yes);
	--tbDailog:AddOptEntry("Cửa hàng tinh lực", energy_sale);
	tbDailog:AddOptEntry("Vật phẩm đúc", onFoundry);
	--tbDailog:AddOptEntry("Vật phẩm khảm nạm", jewel_yes);
	tbDailog:AddOptEntry("Xử lý <trang bị đã bị hỏng>", deal_brokenequip);
	tbDailog:AddOptEntry("Ta đến nhận nhiệm vụ Sơ nhập", education_tiejiang);	
	--tbDailog:AddOptEntry("Nhân tiện ghé qua thôi", no, {});
	tbDailog:Show()
end;
--------固定对话 新手村------
function tiejiang_village(...)
	local aryParam = arg;
	local aryDescribe = {
		--szDialog,		--铁匠的说话，在各城市铁匠处
		"Giao dịch/yes",
		
		--Change request 04/06/2011, đóng chế tạo trang bị bạch kim - Modified by DinhHQ - 20110605
		"Vật phẩm đúc/onFoundry",
		
		"Ta đến nhận nhiệm vụ Sơ nhập/tboss",
		"Nhân tiện ghé qua thôi/no",
	};
	
	if (getn(aryParam) == 0) then
		tinsert(aryDescribe, 1, TIEJIANG_DIALOG)
	else
		for i = 1, getn(aryParam) do
			if (i == 1) then
				tinsert(aryDescribe, 1, aryParam[i]);
			else
				tinsert(aryDescribe, 2, aryParam[i]);
			end;
		end;
	end;
	CreateTaskSay(aryDescribe);
end;

--------镶嵌--------
function jewel_yes()
	CreateTaskSay({"<dec><npc>Thủy tinh khảm nạm liên quan đến sự cân bằng ngũ hành, phương pháp chuyển linh khí tuyệt nhiên không thể dùng sức người được, không hẳn như đại hiệp hi vọng thành vật phẩm tuyệt thế nhân gian, mà vũ khí đồ phổ và vực ngoài kỳ trân chỉ giúp chuyển đổi đẳng cấp của trang bị. Các hạ muốn khảm nạm trang bị này không?", "Bắt đầu khảm nạm/jewel_yes1", "Liên quan khảm nạm/help", "Để ta suy nghĩ kỹ lại xem/no"});
end

function jewel_yes1()
	EnchaseItem()
end

-------No--------
function no()
end;

------精力-------
function energy_sale()
	CreateStores();
	AddShop2Stores(174, "Cửa hàng tinh lực", 15, 100, "fBuyCallBack(%d,%d)");
	OpenStores();
end

function fBuyCallBack(nItemIdx, nPrice)
	local nCount = 1
	local itemgenre, itemdetail, itemParticular = GetItemProp(nItemIdx)
	if itemgenre == 6 and itemdetail == 1 and itemParticular == 2317 then
		-- 试炼帖
		AddStatData("jlxiaohao_shiliantiegoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 2355 then
		-- 玄天锦囊
		AddStatData("jlxiaohao_xuantiangoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 2369 then
		-- 青驹令
		AddStatData("jlxiaohao_qingjulinggoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 2353 then
		-- 云鹿令
		AddStatData("jlxiaohao_yunlulinggoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 2352 then
		-- 苍狼令
		AddStatData("jlsxiaohao_canglanglinggoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 2351 then
		-- 玄猿令
		AddStatData("jlxiaohao_xuanyuanlinggoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 2350 then
		-- 紫蟒令
		AddStatData("jlxiaohao_zimanglinggoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 2744 then
		-- 如意钥匙
		AddStatData("jlxiaohao_ruyiyaoshigoumai", nCount)
	elseif itemgenre == 6 and itemdetail == 1 and itemParticular == 1617 then
		-- 炎帝令
		AddStatData("jlxiaohao_yandilinggoumai", nCount)
	end											
	return 1
end
